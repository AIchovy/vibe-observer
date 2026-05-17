use observer_core::{db, pricing};
use observer_ingest::{materialize, scanner};
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

#[test]
fn golden_end_to_end_backfill_and_materialize() {
    let tmp = tempfile::tempdir().unwrap();
    let db_path = tmp.path().join("observer.db");
    let mut conn = db::open_at(&db_path).unwrap();
    pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

    let files = scanner::list_jsonl_files(&fixture_dir());
    assert!(!files.is_empty(), "fixture must have at least one .jsonl");

    let backfill = scanner::backfill_files(&mut conn, &files, None).unwrap();
    // Synth SessionStart (added by scanner) + 1 session_start line + 2 assistant
    // + 1 summary = SessionStart (synth) + SessionStart (line) + 2 Stop
    // + 3 PostToolUse + 1 PostCompact. However synth_SessionStart and line's
    // SessionStart share session_id+timestamp+event_type+payload(id) — the
    // synth uses {"id":"synth"} so dedup_key differs → both inserted = 8.
    assert_eq!(backfill.events_inserted, 8);

    let mat = materialize::materialize_all(&mut conn).unwrap();
    // Two SessionStart events (synth + line) ⇒ sessions_touched = 2.
    assert_eq!(mat.sessions_touched, 2);
    assert_eq!(mat.tool_calls_inserted, 3);
    assert_eq!(mat.messages_inserted, 2);
    assert!(mat.compactions_inserted >= 1);

    let (model, input, output, cache_r, cost, tools, compacts): (
        Option<String>, i64, i64, i64, f64, i64, i64
    ) = conn.query_row(
        "SELECT model, input_tokens, output_tokens, cache_read_tokens, cost_usd, tool_call_count, compact_count
         FROM sessions WHERE session_id='aaa'",
        [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?))
    ).unwrap();
    assert_eq!(model.as_deref(), Some("claude-sonnet-4-6"));
    assert_eq!(input, 400);
    assert_eq!(output, 200);
    assert_eq!(cache_r, 800);
    assert!(cost > 0.0);
    assert_eq!(tools, 3);
    assert_eq!(compacts, 1);

    // Idempotency: re-running both phases is a no-op.
    let b2 = scanner::backfill_files(&mut conn, &files, None).unwrap();
    assert_eq!(b2.events_inserted, 0);
    let m2 = materialize::materialize_all(&mut conn).unwrap();
    assert_eq!(m2.events_processed, 0);

    let path: String = conn
        .query_row("SELECT path FROM projects LIMIT 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(path, "/Users/me/code/golden");
}
