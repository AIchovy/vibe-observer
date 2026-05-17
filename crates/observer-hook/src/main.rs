//! observer-hook: invoked by Claude Code as a subprocess per hook event.
//! Contract: read JSON from stdin, write a row to raw_events, exit 0 always.

use anyhow::{Context, Result};
use chrono::Utc;
use observer_core::{db, events::EventType, paths};
use rusqlite::{params, Connection};
use std::io::Read;
use std::str::FromStr;
use std::time::Duration;

const STDIN_READ_TIMEOUT_SECS: u64 = 5;

fn main() {
    // Top-level: never propagate errors. Log and exit 0.
    if let Err(e) = run() {
        let msg = format!("hook failed: {e:#}");
        log_err(&msg);
        // Try also to surface the failure to the user via the audit table.
        if let Ok(conn) = db::open_default() {
            log_hook_failure(&conn, "run", &msg);
        }
    }
    std::process::exit(0);
}

fn run() -> Result<()> {
    let event_type_arg = std::env::args()
        .nth(1)
        .context("missing event-type argument")?;
    let event_type = EventType::from_str(&event_type_arg)
        .with_context(|| format!("invalid event type {event_type_arg}"))?;

    let payload = read_stdin_with_timeout(Duration::from_secs(STDIN_READ_TIMEOUT_SECS))?;
    let payload_json: serde_json::Value =
        serde_json::from_str(&payload).context("stdin is not valid JSON")?;

    let session_id = extract_session_id(&payload_json);
    let ts = extract_ts(&payload_json);

    let conn = db::open_default().context("opening observer.db")?;
    insert_raw_event(&conn, event_type, session_id.as_deref(), ts, &payload_json)?;
    bump_ingest_signal(&conn)?;
    // Don't write a transparency_log row per event — that's pure noise
    // (~3000 rows per busy session). The Hook Activity panel in the UI
    // derives its data from raw_events itself, and any per-event failure
    // is recorded by the caller via log_transparency below.
    Ok(())
}

fn read_stdin_with_timeout(timeout: Duration) -> Result<String> {
    use std::sync::mpsc;
    use std::thread;

    let (tx, rx) = mpsc::channel::<Result<String>>();
    thread::spawn(move || {
        let mut buf = String::new();
        let res = std::io::stdin()
            .read_to_string(&mut buf)
            .map(|_| buf)
            .map_err(anyhow::Error::from);
        let _ = tx.send(res);
    });
    match rx.recv_timeout(timeout) {
        Ok(r) => r,
        Err(_) => anyhow::bail!("stdin read timed out after {:?}", timeout),
    }
}

fn extract_session_id(v: &serde_json::Value) -> Option<String> {
    for key in ["session_id", "sessionId"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            return Some(s.to_string());
        }
    }
    None
}

fn extract_ts(v: &serde_json::Value) -> chrono::DateTime<chrono::Utc> {
    for key in ["timestamp", "ts", "time"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            if let Ok(t) = chrono::DateTime::parse_from_rfc3339(s) {
                return t.with_timezone(&chrono::Utc);
            }
        }
    }
    Utc::now()
}

fn insert_raw_event(
    conn: &Connection,
    event_type: EventType,
    session_id: Option<&str>,
    ts: chrono::DateTime<chrono::Utc>,
    payload: &serde_json::Value,
) -> Result<()> {
    let payload_str = serde_json::to_string(payload)?;
    let ingest_ts = Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO raw_events (ts, event_type, session_id, source, payload, ingest_ts, dedup_key)
         VALUES (?1, ?2, ?3, 'hook', ?4, ?5, NULL)",
        params![
            ts.to_rfc3339(),
            event_type.to_string(),
            session_id,
            payload_str,
            ingest_ts,
        ],
    )?;
    Ok(())
}

fn bump_ingest_signal(conn: &Connection) -> Result<()> {
    let last_id: i64 = conn.query_row("SELECT MAX(id) FROM raw_events", [], |r| {
        r.get::<_, Option<i64>>(0).map(|v| v.unwrap_or(0))
    })?;
    conn.execute(
        "UPDATE ingest_signal SET last_event_id = ?1, updated_at = ?2 WHERE id = 1",
        params![last_id, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

/// Append a single failure row to transparency_log. The success path is
/// silent — successes are visible via `raw_events` itself, which the UI's
/// Hook Activity panel reads to compute per-event last-fired / count.
/// We never want this table to grow at the per-event rate.
fn log_hook_failure(conn: &Connection, action: &str, err: &str) {
    let _ = conn.execute(
        "INSERT INTO transparency_log (ts, actor, action, detail, ok, error_msg)
         VALUES (?1, 'hook', ?2, NULL, 0, ?3)",
        params![Utc::now().to_rfc3339(), action, err],
    );
}

fn log_err(msg: &str) {
    // Best-effort, never panic.
    let Ok(log_dir) = paths::log_dir() else {
        return;
    };
    let path = log_dir.join("hook.log");
    use std::io::Write;
    let line = format!("[{}] {msg}\n", Utc::now().to_rfc3339());
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}
