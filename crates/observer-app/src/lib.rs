//! Tauri 2 entrypoint exposed as a library so platform binaries (main.rs)
//! and mobile entrypoints can share the same setup.

use observer_core::{db, pricing};

pub mod commands;
mod install;
mod tray;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Apply embedded pricing on startup (idempotent).
            if let Ok(conn) = db::open_default() {
                if let Ok(p) = pricing::embedded() {
                    let _ = pricing::sync_into_db(&conn, &p);
                }
            }
            commands::realtime::spawn(app.handle().clone());
            // If hooks are installed, reconcile them against the current
            // SUPPORTED_EVENTS list so upgrades pick up new events / async
            // flags automatically. Best-effort; failures get swallowed
            // because launching the app must never break the user's config.
            let _ = install::reconcile_if_installed();
            // Run a backfill + materialize pass in the background on every
            // launch so the Dashboard reflects new JSONL data even when no
            // hooks are installed yet.
            commands::startup::spawn(app.handle().clone());
            // Install the menu-bar tray icon and convert main-window close
            // into hide so the app keeps running in the background.
            if let Err(e) = tray::install(app.handle()) {
                eprintln!("tray install failed: {e:#}");
            }
            tray::intercept_main_close(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_summary,
            commands::list_recent_sessions,
            commands::get_transparency_log,
            commands::observer_status,
            commands::purge_noisy_audit,
            commands::get_user_settings,
            commands::set_user_settings,
            commands::cost_by_project,
            commands::project_worktrees,
            commands::cost_by_model,
            commands::cost_by_tool,
            commands::daily_cost_trend,
            commands::cache_stats,
            commands::top_sessions,
            commands::tool_heatmap,
            commands::top_tools_by_calls,
            commands::file_access,
            commands::loop_warnings,
            commands::session_detail,
            commands::session_timeline,
            commands::session_spans,
            commands::efficiency_sessions,
            commands::file_session_uses,
            commands::trigger_backfill,
            commands::hook_install_preview,
            commands::hook_install_apply,
            commands::hook_uninstall,
            commands::dry_run_check,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        // Switching from .run(context) to .build(context)?.run(closure)
        // gives us access to RunEvent — specifically Reopen, which fires
        // when the user clicks the macOS dock icon while no window is
        // visible. Standard menu-bar-app behaviour: bring the dashboard
        // back instead of leaving the click silent.
        .run(|app, event| {
            if let tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } = event
            {
                tray::handle_reopen(app);
            }
        });
}
