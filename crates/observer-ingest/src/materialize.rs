//! Project raw_events into typed materialized tables (sessions, tool_calls,
//! messages, compactions, projects). Idempotent: every run starts from
//! materialization_state.last_materialized_event_id and only processes new rows.

use anyhow::Result;
use chrono::{NaiveDate, Utc};
use observer_core::events::EventType;
use observer_core::pricing;
use rusqlite::{params, Connection};

#[derive(Debug, Clone, Default)]
pub struct MaterializeReport {
    pub events_processed: usize,
    pub sessions_touched: usize,
    pub tool_calls_inserted: usize,
    pub messages_inserted: usize,
    pub compactions_inserted: usize,
}

pub fn materialize_all(conn: &mut Connection) -> Result<MaterializeReport> {
    let last_id: i64 = conn.query_row(
        "SELECT last_materialized_event_id FROM materialization_state WHERE id=1",
        [],
        |r| r.get(0),
    )?;
    let mut report = MaterializeReport::default();
    let max_id: i64 = conn
        .query_row("SELECT COALESCE(MAX(id), 0) FROM raw_events", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);
    if max_id <= last_id {
        return Ok(report);
    }

    let tx = conn.transaction()?;
    {
        let rows: Vec<(i64, String, String, Option<String>, String, String)> = {
            let mut stmt = tx.prepare(
                "SELECT id, ts, event_type, session_id, source, payload
                 FROM raw_events
                 WHERE id > ?1
                 ORDER BY id ASC",
            )?;
            let collected: Result<Vec<_>, _> = stmt
                .query_map(params![last_id], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                    ))
                })?
                .collect();
            collected?
        };

        for (event_id, ts, event_type_str, session_id, _source, payload_str) in &rows {
            report.events_processed += 1;
            let Some(sid) = session_id else {
                continue;
            };
            let Ok(event_type) = event_type_str.parse::<EventType>() else {
                continue;
            };
            let payload: serde_json::Value =
                serde_json::from_str(payload_str).unwrap_or(serde_json::Value::Null);

            match event_type {
                EventType::SessionStart => {
                    upsert_session_start(&tx, sid, ts, &payload)?;
                    report.sessions_touched += 1;
                }
                EventType::SessionEnd => {
                    update_session_end(&tx, sid, ts)?;
                }
                EventType::CwdChanged => {
                    update_session_cwd(&tx, sid, &payload)?;
                }
                EventType::Stop => {
                    let inserted =
                        insert_message_and_accumulate(&tx, sid, ts, *event_id, &payload)?;
                    if inserted {
                        report.messages_inserted += 1;
                    }
                }
                EventType::PostToolUse => {
                    let inserted = insert_tool_call(&tx, sid, ts, *event_id, &payload)?;
                    if inserted {
                        report.tool_calls_inserted += 1;
                    }
                }
                EventType::PreCompact | EventType::PostCompact => {
                    let inserted =
                        insert_compaction(&tx, sid, ts, *event_id, &payload, event_type)?;
                    if inserted {
                        report.compactions_inserted += 1;
                    }
                }
                EventType::ToolResult => {
                    apply_tool_result(&tx, &payload)?;
                }
                _ => { /* PreToolUse / FileChanged / Notification — ignored for Phase 1 */ }
            }
        }

        if let Some(max) = rows.iter().map(|r| r.0).max() {
            tx.execute(
                "UPDATE materialization_state SET last_materialized_event_id=?1 WHERE id=1",
                params![max],
            )?;
        }
    }
    tx.commit()?;
    Ok(report)
}

fn upsert_session_start(
    tx: &Connection,
    session_id: &str,
    ts: &str,
    payload: &serde_json::Value,
) -> Result<()> {
    let project_path = payload
        .get("cwd")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let now = Utc::now().to_rfc3339();
    tx.execute(
        "INSERT INTO sessions (session_id, project_path, started_at, materialized_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(session_id) DO UPDATE SET
             project_path = COALESCE(sessions.project_path, excluded.project_path),
             started_at = MIN(sessions.started_at, excluded.started_at),
             materialized_at = excluded.materialized_at",
        params![session_id, project_path, ts, now],
    )?;
    if let Some(p) = project_path.as_deref() {
        tx.execute(
            "INSERT INTO projects (path, display_name, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?3)
             ON CONFLICT(path) DO UPDATE SET last_seen = excluded.last_seen",
            params![p, basename(p), ts],
        )?;
    }
    Ok(())
}

fn update_session_end(tx: &Connection, session_id: &str, ts: &str) -> Result<()> {
    tx.execute(
        "UPDATE sessions SET ended_at = ?1, materialized_at = ?2 WHERE session_id = ?3",
        params![ts, Utc::now().to_rfc3339(), session_id],
    )?;
    Ok(())
}

fn update_session_cwd(
    tx: &Connection,
    session_id: &str,
    payload: &serde_json::Value,
) -> Result<()> {
    let Some(p) = payload.get("cwd").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    tx.execute(
        "UPDATE sessions SET project_path = ?1 WHERE session_id = ?2",
        params![p, session_id],
    )?;
    Ok(())
}

fn insert_message_and_accumulate(
    tx: &Connection,
    session_id: &str,
    ts: &str,
    _raw_event_id: i64,
    payload: &serde_json::Value,
) -> Result<bool> {
    let usage = payload
        .get("message")
        .and_then(|m| m.get("usage"))
        .or_else(|| payload.get("usage"));
    let Some(usage) = usage else {
        return Ok(false);
    };
    let model = payload
        .get("message")
        .and_then(|m| m.get("model"))
        .and_then(|v| v.as_str())
        .or_else(|| payload.get("model").and_then(|v| v.as_str()))
        .unwrap_or("unknown")
        .to_string();
    let input = usage
        .get("input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let output = usage
        .get("output_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let cache_read = usage
        .get("cache_read_input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let cache_write = usage
        .get("cache_creation_input_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);

    let as_of = NaiveDate::parse_from_str(&ts[..10], "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());
    let cost = pricing::cost_usd(tx, &model, as_of, input, output, cache_read, cache_write)?;

    let next_seq: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(seq), -1) + 1 FROM messages WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let n = tx.execute(
        "INSERT OR IGNORE INTO messages (session_id, seq, ts, model,
            input_tokens, output_tokens, cache_read_tokens, cache_write_tokens, cost_usd)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            session_id,
            next_seq,
            ts,
            model,
            input as i64,
            output as i64,
            cache_read as i64,
            cache_write as i64,
            cost
        ],
    )?;

    // Accumulate into sessions row. Ensure the session exists first.
    ensure_session_row(tx, session_id, ts)?;
    tx.execute(
        "UPDATE sessions SET
             model = COALESCE(?1, model),
             input_tokens = input_tokens + ?2,
             output_tokens = output_tokens + ?3,
             cache_read_tokens = cache_read_tokens + ?4,
             cache_write_tokens = cache_write_tokens + ?5,
             cost_usd = cost_usd + ?6,
             materialized_at = ?7
         WHERE session_id = ?8",
        params![
            model,
            input as i64,
            output as i64,
            cache_read as i64,
            cache_write as i64,
            cost,
            Utc::now().to_rfc3339(),
            session_id
        ],
    )?;

    Ok(n > 0)
}

fn insert_tool_call(
    tx: &Connection,
    session_id: &str,
    ts: &str,
    raw_event_id: i64,
    payload: &serde_json::Value,
) -> Result<bool> {
    let tool_name = payload
        .get("name")
        .and_then(|v| v.as_str())
        .or_else(|| payload.get("tool_name").and_then(|v| v.as_str()))
        .unwrap_or("Unknown")
        .to_string();
    let tool_use_id = payload
        .get("id")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let input_summary = payload
        .get("input")
        .map(|v| truncate_summary(&v.to_string(), 200));
    let duration_ms = payload.get("duration_ms").and_then(|v| v.as_i64());
    let success = payload
        .get("success")
        .and_then(|v| v.as_bool())
        .map(|b| if b { 1i64 } else { 0i64 });

    let next_seq: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(seq), -1) + 1 FROM tool_calls WHERE session_id = ?1",
            params![session_id],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let n = tx.execute(
        "INSERT OR IGNORE INTO tool_calls
            (session_id, seq, tool_name, started_at, duration_ms, input_summary, success, raw_event_id, tool_use_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            session_id, next_seq, tool_name, ts,
            duration_ms, input_summary, success, raw_event_id, tool_use_id
        ],
    )?;

    if n > 0 {
        ensure_session_row(tx, session_id, ts)?;
        tx.execute(
            "UPDATE sessions SET tool_call_count = tool_call_count + 1,
                                  materialized_at = ?1
             WHERE session_id = ?2",
            params![Utc::now().to_rfc3339(), session_id],
        )?;
    }
    Ok(n > 0)
}

/// Apply a ToolResult event: UPDATE tool_calls.success for the matching
/// tool_use_id. Idempotent — overwriting success with the same value is fine.
fn apply_tool_result(tx: &Connection, payload: &serde_json::Value) -> Result<()> {
    let Some(id) = payload.get("tool_use_id").and_then(|v| v.as_str()) else {
        return Ok(());
    };
    let is_error = payload
        .get("is_error")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let success = if is_error { 0i64 } else { 1i64 };
    tx.execute(
        "UPDATE tool_calls SET success = ?1 WHERE tool_use_id = ?2",
        params![success, id],
    )?;
    Ok(())
}

fn insert_compaction(
    tx: &Connection,
    session_id: &str,
    ts: &str,
    raw_event_id: i64,
    payload: &serde_json::Value,
    event_type: EventType,
) -> Result<bool> {
    let (before, after) = match event_type {
        EventType::PreCompact => (payload.get("tokens").and_then(|v| v.as_i64()), None),
        EventType::PostCompact => (
            payload.get("tokens_before").and_then(|v| v.as_i64()),
            payload.get("tokens_after").and_then(|v| v.as_i64()),
        ),
        _ => (None, None),
    };

    let n = tx.execute(
        "INSERT INTO compactions (session_id, ts, tokens_before, tokens_after, raw_event_id)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![session_id, ts, before, after, raw_event_id],
    )?;
    if n > 0 && event_type == EventType::PostCompact {
        ensure_session_row(tx, session_id, ts)?;
        tx.execute(
            "UPDATE sessions SET compact_count = compact_count + 1 WHERE session_id = ?1",
            params![session_id],
        )?;
    }
    Ok(n > 0)
}

/// Make sure a session row exists before we try to UPDATE it. Useful when
/// events arrive out of order or when a hook session was never opened via
/// SessionStart (rare but possible).
fn ensure_session_row(tx: &Connection, session_id: &str, ts: &str) -> Result<()> {
    tx.execute(
        "INSERT OR IGNORE INTO sessions (session_id, started_at, materialized_at)
         VALUES (?1, ?2, ?3)",
        params![session_id, ts, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

/// Truncate `s` to at most `max_bytes` bytes, ending on a UTF-8 char boundary.
/// Appends `…` (ellipsis) when truncation occurred.
fn truncate_summary(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    // Find the largest char-boundary index `<= max_bytes`.
    let mut cut = max_bytes;
    while cut > 0 && !s.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &s[..cut])
}

fn basename(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_core::{db, pricing};

    fn insert_raw(
        conn: &Connection,
        event_type: &str,
        session_id: &str,
        ts: &str,
        payload: serde_json::Value,
    ) {
        conn.execute(
            "INSERT INTO raw_events (ts, event_type, session_id, source, payload, ingest_ts, dedup_key)
             VALUES (?1, ?2, ?3, 'jsonl', ?4, ?5, ?6)",
            params![
                ts, event_type, session_id,
                payload.to_string(),
                Utc::now().to_rfc3339(),
                format!("k-{event_type}-{ts}-{session_id}"),
            ],
        ).unwrap();
    }

    #[test]
    fn materialize_session_start_creates_session_and_project() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        insert_raw(
            &conn,
            "SessionStart",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"cwd": "/Users/me/code/proj-a"}),
        );

        let report = materialize_all(&mut conn).unwrap();
        assert_eq!(report.events_processed, 1);
        assert_eq!(report.sessions_touched, 1);

        let pp: String = conn
            .query_row(
                "SELECT project_path FROM sessions WHERE session_id='s1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(pp, "/Users/me/code/proj-a");

        let pcount: i64 = conn
            .query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))
            .unwrap();
        assert_eq!(pcount, 1);
    }

    #[test]
    fn materialize_stop_accumulates_tokens_and_cost() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        insert_raw(
            &conn,
            "SessionStart",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"cwd": "/p"}),
        );
        insert_raw(
            &conn,
            "Stop",
            "s1",
            "2026-05-15T10:01:00Z",
            serde_json::json!({
                "message": {"model": "claude-opus-4-7",
                            "usage": {"input_tokens": 1_000_000, "output_tokens": 0}}
            }),
        );

        let _ = materialize_all(&mut conn).unwrap();
        let (input, cost): (i64, f64) = conn
            .query_row(
                "SELECT input_tokens, cost_usd FROM sessions WHERE session_id='s1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(input, 1_000_000);
        assert!((cost - 15.0).abs() < 1e-6);
    }

    #[test]
    fn truncate_summary_respects_utf8_boundaries() {
        // Pure ASCII shorter than limit — returned unchanged.
        assert_eq!(truncate_summary("hello", 10), "hello");
        // ASCII longer than limit — clean cut, ellipsis appended.
        assert_eq!(truncate_summary("0123456789", 5), "01234…");
        // Multi-byte char crossing the limit must not panic, must end on boundary.
        let s = "abc心".repeat(50); // each "心" is 3 bytes
        let out = truncate_summary(&s, 200);
        assert!(out.is_char_boundary(out.len()));
        assert!(out.ends_with('…'));
    }

    #[test]
    fn materialize_tolerates_multibyte_input_summary() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        let big = "中文".repeat(500); // ~3000 bytes
        insert_raw(
            &conn,
            "PostToolUse",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"name":"Bash","id":"tu1","input":{"command": big}}),
        );

        let r = materialize_all(&mut conn).unwrap();
        assert_eq!(r.tool_calls_inserted, 1);
        let summary: String = conn
            .query_row(
                "SELECT input_summary FROM tool_calls WHERE session_id='s1' LIMIT 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(summary.ends_with('…'));
        assert!(summary.is_char_boundary(summary.len() - '…'.len_utf8()));
    }

    #[test]
    fn tool_result_back_fills_success() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        // Two PostToolUse + one ToolResult that marks the first as failed.
        insert_raw(
            &conn,
            "PostToolUse",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"name":"Bash","id":"tu_a","input":{"command":"make"}}),
        );
        insert_raw(
            &conn,
            "PostToolUse",
            "s1",
            "2026-05-15T10:00:01Z",
            serde_json::json!({"name":"Read","id":"tu_b","input":{"file_path":"/x"}}),
        );
        insert_raw(
            &conn,
            "ToolResult",
            "s1",
            "2026-05-15T10:00:02Z",
            serde_json::json!({"tool_use_id":"tu_a","is_error":true}),
        );
        insert_raw(
            &conn,
            "ToolResult",
            "s1",
            "2026-05-15T10:00:03Z",
            serde_json::json!({"tool_use_id":"tu_b","is_error":false}),
        );

        materialize_all(&mut conn).unwrap();

        let bash_success: Option<i64> = conn
            .query_row(
                "SELECT success FROM tool_calls WHERE tool_use_id='tu_a'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let read_success: Option<i64> = conn
            .query_row(
                "SELECT success FROM tool_calls WHERE tool_use_id='tu_b'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            bash_success,
            Some(0),
            "failed Bash must be marked success=0"
        );
        assert_eq!(
            read_success,
            Some(1),
            "successful Read must be marked success=1"
        );
    }

    #[test]
    fn tool_result_without_matching_tool_use_is_a_noop() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();
        // ToolResult arrives before any PostToolUse — must not error or
        // create phantom rows.
        insert_raw(
            &conn,
            "ToolResult",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"tool_use_id":"orphan","is_error":true}),
        );
        materialize_all(&mut conn).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tool_calls", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn materialize_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        insert_raw(
            &conn,
            "PostToolUse",
            "s1",
            "2026-05-15T10:00:00Z",
            serde_json::json!({"name":"Read","id":"tu1"}),
        );
        materialize_all(&mut conn).unwrap();
        let r2 = materialize_all(&mut conn).unwrap();
        assert_eq!(r2.events_processed, 0);

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM tool_calls WHERE session_id='s1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
