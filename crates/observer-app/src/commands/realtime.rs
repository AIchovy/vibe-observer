use anyhow::Result;
use notify::{EventKind, RecursiveMode, Watcher};
use observer_core::{db, paths};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub fn spawn(app: AppHandle) {
    let last_emitted = Arc::new(AtomicI64::new(0));

    // FSEvents watcher on observer.db-wal.
    let app_fs = app.clone();
    let last_fs = last_emitted.clone();
    std::thread::spawn(move || {
        if let Err(e) = run_fs_watcher(app_fs, last_fs) {
            eprintln!("fs watcher failed: {e:#}");
        }
    });

    // Polling fallback / cooperative ticker.
    let app_poll = app.clone();
    let last_poll = last_emitted;
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL_INTERVAL);
        let _ = check_and_emit(&app_poll, &last_poll);
    });
}

fn run_fs_watcher(app: AppHandle, last_emitted: Arc<AtomicI64>) -> Result<()> {
    let db_path = paths::db_path()?;
    let wal_path = {
        let mut s = db_path.clone().into_os_string();
        s.push("-wal");
        std::path::PathBuf::from(s)
    };
    // Ensure file exists so notify can watch it.
    let _ = db::open_default();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            let _ = tx.send(ev);
        }
    })?;
    // Watch the WAL file (or parent dir if WAL doesn't yet exist).
    let target = if wal_path.exists() {
        wal_path.clone()
    } else {
        db_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| std::path::PathBuf::from("."))
    };
    watcher.watch(&target, RecursiveMode::NonRecursive)?;
    for ev in rx {
        if matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_)) {
            let _ = check_and_emit(&app, &last_emitted);
        }
    }
    Ok(())
}

fn check_and_emit(app: &AppHandle, last_emitted: &Arc<AtomicI64>) -> Result<()> {
    let conn = db::open_default()?;
    let current: i64 = conn
        .query_row(
            "SELECT last_event_id FROM ingest_signal WHERE id=1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let prev = last_emitted.load(Ordering::Acquire);
    if current > prev {
        last_emitted.store(current, Ordering::Release);
        // Materialize whatever is new so the UI sees up-to-date rows.
        let mut conn2 = db::open_default()?;
        let _ = observer_ingest::materialize::materialize_all(&mut conn2);
        let _ = app.emit(
            "ingest:new",
            serde_json::json!({ "last_event_id": current }),
        );
    }
    Ok(())
}
