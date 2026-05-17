//! Backfill + materialize on app startup. Runs in a background thread so it
//! never blocks the main Tauri loop, emitting progress events to the frontend.
//!
//! Events emitted:
//! - `backfill:start` — `{ files_total }` (after we know how many files to scan)
//! - `backfill:progress` — `{ files_done, files_total, events }` (per file)
//! - `backfill:done` — `{ files_scanned, events_inserted }`
//! - `ingest:new` — `{ last_event_id }` (also emitted by realtime watcher;
//!   the frontend uses this single event for invalidate-and-refetch)

use observer_core::db;
use observer_ingest::{materialize, scanner};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// Module-level guard so we don't run two concurrent backfills.
static RUNNING: Mutex<bool> = Mutex::new(false);

pub fn spawn(app: AppHandle) {
    std::thread::spawn(move || {
        if let Err(e) = run(&app) {
            eprintln!("startup backfill failed: {e:#}");
            let _ = app.emit(
                "backfill:error",
                serde_json::json!({ "error": format!("{e:#}") }),
            );
        }
    });
}

/// Public entry — also called by the manual `trigger_backfill` Tauri command.
pub fn run(app: &AppHandle) -> anyhow::Result<()> {
    {
        let mut g = RUNNING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *g {
            return Ok(()); // already running; the other thread will emit done.
        }
        *g = true;
    }
    let _guard = scopeguard::guard((), |_| {
        let mut g = RUNNING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *g = false;
    });

    let mut conn = db::open_default()?;

    // 1) Discover files first so we can emit a total up front.
    let root = observer_core::paths::claude_home()?.join("projects");
    let files = if root.exists() {
        scanner::list_jsonl_files(&root)
    } else {
        Vec::new()
    };
    let total = files.len();
    let _ = app.emit(
        "backfill:start",
        serde_json::json!({ "files_total": total }),
    );

    // 2) Backfill with progress.
    let app_clone = app.clone();
    let progress = move |done: usize, total: usize, events: usize| {
        let _ = app_clone.emit(
            "backfill:progress",
            serde_json::json!({ "files_done": done, "files_total": total, "events": events }),
        );
    };
    let report = if total > 0 {
        scanner::backfill_files(&mut conn, &files, Some(&progress))?
    } else {
        scanner::BackfillReport {
            files_scanned: 0,
            events_inserted: 0,
            lines_failed: 0,
        }
    };

    // 3) Materialize so the Dashboard sees fresh rows.
    let _ = materialize::materialize_all(&mut conn)?;

    let _ = app.emit(
        "backfill:done",
        serde_json::json!({
            "files_scanned": report.files_scanned,
            "events_inserted": report.events_inserted,
        }),
    );
    // Also nudge the standard refresh event so React Query invalidates.
    let _ = app.emit("ingest:new", serde_json::json!({ "last_event_id": 0 }));
    Ok(())
}
