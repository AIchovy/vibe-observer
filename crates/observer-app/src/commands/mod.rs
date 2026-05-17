//! Tauri commands.

pub mod queries;
pub mod realtime;
pub mod startup;

use serde::Serialize;

#[derive(Serialize)]
pub struct BackfillStatus {
    pub triggered: bool,
}

#[tauri::command]
pub fn trigger_backfill(app: tauri::AppHandle) -> Result<BackfillStatus, String> {
    startup::spawn(app);
    Ok(BackfillStatus { triggered: true })
}

use crate::install;
use queries::{
    AuditRow, BreakdownRow, CacheStats, DailyPoint, EfficiencyRow, FileAccessRow, FileSessionUse,
    HeatmapCell, LoopWarning, ObserverStatus, SessionDetail, SessionRow, SessionSpan, Summary,
    TimelineItem, UserSettings,
};

fn map_err<E: std::fmt::Display>(e: E) -> String {
    format!("{e}")
}

#[tauri::command]
pub fn get_summary() -> Result<Summary, String> {
    queries::summary_impl().map_err(map_err)
}

#[tauri::command]
pub fn list_recent_sessions(limit: Option<i64>) -> Result<Vec<SessionRow>, String> {
    queries::list_recent_sessions_impl(limit.unwrap_or(20)).map_err(map_err)
}

#[tauri::command]
pub fn get_transparency_log(limit: Option<i64>) -> Result<Vec<AuditRow>, String> {
    queries::transparency_log_impl(limit.unwrap_or(100)).map_err(map_err)
}

#[tauri::command]
pub fn observer_status() -> Result<ObserverStatus, String> {
    queries::observer_status_impl().map_err(map_err)
}

#[tauri::command]
pub fn get_user_settings() -> Result<UserSettings, String> {
    queries::get_user_settings_impl().map_err(map_err)
}

#[tauri::command]
pub fn set_user_settings(settings: UserSettings) -> Result<UserSettings, String> {
    queries::set_user_settings_impl(settings).map_err(map_err)
}

/// One-time cleanup: drop the per-event `insert_raw_event` rows that
/// older versions accumulated. Returns rows deleted.
#[tauri::command]
pub fn purge_noisy_audit() -> Result<i64, String> {
    use rusqlite::params;
    let conn = observer_core::db::open_default().map_err(map_err)?;
    let n = conn
        .execute(
            "DELETE FROM transparency_log WHERE action = 'insert_raw_event'",
            params![],
        )
        .map_err(map_err)?;
    Ok(n as i64)
}

#[tauri::command]
pub fn cost_by_project(days: Option<i64>) -> Result<Vec<BreakdownRow>, String> {
    queries::cost_by_project_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn project_worktrees(root: String, days: Option<i64>) -> Result<Vec<BreakdownRow>, String> {
    queries::project_worktrees_impl(&root, days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn cost_by_model(days: Option<i64>) -> Result<Vec<BreakdownRow>, String> {
    queries::cost_by_model_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn cost_by_tool(days: Option<i64>) -> Result<Vec<BreakdownRow>, String> {
    queries::cost_by_tool_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn daily_cost_trend(days: Option<i64>) -> Result<Vec<DailyPoint>, String> {
    queries::daily_cost_trend_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn cache_stats() -> Result<CacheStats, String> {
    queries::cache_stats_impl().map_err(map_err)
}

#[tauri::command]
pub fn top_sessions(limit: Option<i64>, by: Option<String>) -> Result<Vec<SessionRow>, String> {
    queries::top_sessions_impl(limit.unwrap_or(10), by.as_deref().unwrap_or("cost"))
        .map_err(map_err)
}

#[tauri::command]
pub fn tool_heatmap(days: Option<i64>) -> Result<Vec<HeatmapCell>, String> {
    queries::tool_heatmap_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn top_tools_by_calls(
    days: Option<i64>,
    limit: Option<i64>,
) -> Result<Vec<BreakdownRow>, String> {
    queries::top_tools_by_calls_impl(days.unwrap_or(30), limit.unwrap_or(10)).map_err(map_err)
}

#[tauri::command]
pub fn file_access(days: Option<i64>, limit: Option<i64>) -> Result<Vec<FileAccessRow>, String> {
    queries::file_access_impl(days.unwrap_or(30), limit.unwrap_or(20)).map_err(map_err)
}

#[tauri::command]
pub fn loop_warnings(days: Option<i64>) -> Result<Vec<LoopWarning>, String> {
    queries::loop_warnings_impl(days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn session_detail(session_id: String) -> Result<SessionDetail, String> {
    queries::session_detail_impl(&session_id).map_err(map_err)
}

#[tauri::command]
pub fn session_timeline(session_id: String) -> Result<Vec<TimelineItem>, String> {
    queries::session_timeline_impl(&session_id).map_err(map_err)
}

#[tauri::command]
pub fn session_spans(session_id: String) -> Result<Vec<SessionSpan>, String> {
    queries::session_spans_impl(&session_id).map_err(map_err)
}

#[tauri::command]
pub fn efficiency_sessions(
    days: Option<i64>,
    min_cost: Option<f64>,
    limit: Option<i64>,
) -> Result<Vec<EfficiencyRow>, String> {
    queries::efficiency_sessions_impl(
        days.unwrap_or(30),
        min_cost.unwrap_or(1.0),
        limit.unwrap_or(10),
    )
    .map_err(map_err)
}

#[tauri::command]
pub fn file_session_uses(path: String, days: Option<i64>) -> Result<Vec<FileSessionUse>, String> {
    queries::file_session_uses_impl(&path, days.unwrap_or(30)).map_err(map_err)
}

#[tauri::command]
pub fn hook_install_preview() -> Result<install::InstallPreview, String> {
    install::preview().map_err(map_err)
}
#[tauri::command]
pub fn hook_install_apply() -> Result<install::InstallReport, String> {
    install::apply().map_err(map_err)
}
#[tauri::command]
pub fn hook_uninstall() -> Result<install::UninstallReport, String> {
    install::uninstall().map_err(map_err)
}
#[tauri::command]
pub fn dry_run_check() -> Result<install::DryRunReport, String> {
    install::dry_run().map_err(map_err)
}
