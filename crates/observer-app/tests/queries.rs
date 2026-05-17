//! Integration test for the Dashboard query functions.
//! Seeds raw_events for two sessions/projects, runs materialization, then
//! validates each query's output shape.

use chrono::Utc;
use observer_core::{db, pricing};
use observer_ingest::materialize;
use rusqlite::params;
use std::sync::Mutex;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn setup() -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
    let g = match ENV_LOCK.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    let tmp = tempfile::tempdir().unwrap();
    std::env::set_var("HOME", tmp.path());
    (tmp, g)
}

fn insert_raw(
    conn: &rusqlite::Connection,
    event_type: &str,
    session_id: &str,
    ts: &str,
    payload: serde_json::Value,
) {
    conn.execute(
        "INSERT INTO raw_events (ts, event_type, session_id, source, payload, ingest_ts, dedup_key)
         VALUES (?1, ?2, ?3, 'jsonl', ?4, ?5, ?6)",
        params![
            ts,
            event_type,
            session_id,
            payload.to_string(),
            Utc::now().to_rfc3339(),
            format!("k-{event_type}-{ts}-{session_id}"),
        ],
    )
    .unwrap();
}

fn seed(conn: &rusqlite::Connection) {
    // Session 1: 2 tool calls (1 Read, 1 Bash failure), one assistant message
    insert_raw(
        conn,
        "SessionStart",
        "sess-a",
        "2026-05-15T10:00:00Z",
        serde_json::json!({"cwd": "/p/alpha"}),
    );
    insert_raw(
        conn,
        "Stop",
        "sess-a",
        "2026-05-15T10:01:00Z",
        serde_json::json!({
            "message": {"model": "claude-sonnet-4-6",
                        "usage": {"input_tokens": 1000, "output_tokens": 200, "cache_read_input_tokens": 500}}
        }),
    );
    insert_raw(
        conn,
        "PostToolUse",
        "sess-a",
        "2026-05-15T10:00:30Z",
        serde_json::json!({"name": "Read", "id": "tu1", "input": {"file_path": "/p/alpha/x.rs"}}),
    );
    insert_raw(
        conn,
        "PostToolUse",
        "sess-a",
        "2026-05-15T10:00:40Z",
        serde_json::json!({"name": "Bash", "id": "tu2", "success": false, "input": {"command": "make"}}),
    );

    // Session 2: 3 reads of same file (loop warning), in another project
    insert_raw(
        conn,
        "SessionStart",
        "sess-b",
        "2026-05-15T11:00:00Z",
        serde_json::json!({"cwd": "/p/beta"}),
    );
    for i in 0..3 {
        insert_raw(
            conn,
            "PostToolUse",
            "sess-b",
            &format!("2026-05-15T11:0{i}:00Z"),
            serde_json::json!({"name": "Read", "id": format!("r{i}"), "input": {"file_path": "/p/beta/loop.rs"}}),
        );
    }
}

#[test]
fn queries_return_expected_shapes() {
    let (_tmp, _g) = setup();
    let db_path = observer_core::paths::db_path().unwrap();
    let mut conn = db::open_at(&db_path).unwrap();
    pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();
    seed(&conn);
    materialize::materialize_all(&mut conn).unwrap();

    // by project (use a wide window so our 2026-05-15 fixture is included
    // regardless of current calendar date)
    let projects = observer_app_lib::commands::queries::cost_by_project_impl(36500).unwrap();
    assert!(projects.iter().any(|r| r.key == "/p/alpha"));
    assert!(projects.iter().any(|r| r.key == "/p/beta"));

    // by model
    let models = observer_app_lib::commands::queries::cost_by_model_impl(36500).unwrap();
    assert!(models.iter().any(|r| r.key.contains("sonnet")));

    // by tool
    let tools = observer_app_lib::commands::queries::cost_by_tool_impl(36500).unwrap();
    let tool_keys: Vec<_> = tools.iter().map(|r| r.key.as_str()).collect();
    assert!(tool_keys.contains(&"Read"));
    assert!(tool_keys.contains(&"Bash"));

    // daily trend
    let trend = observer_app_lib::commands::queries::daily_cost_trend_impl(36500).unwrap();
    assert!(!trend.is_empty());

    // cache stats
    let cs = observer_app_lib::commands::queries::cache_stats_impl().unwrap();
    assert_eq!(cs.total_input_tokens, 1000);
    assert_eq!(cs.total_cache_read_tokens, 500);
    assert!((cs.overall_hit_rate - 500.0 / 1500.0).abs() < 1e-9);

    // top sessions
    let top = observer_app_lib::commands::queries::top_sessions_impl(10, "cost").unwrap();
    assert!(!top.is_empty());

    // heatmap
    let hm = observer_app_lib::commands::queries::tool_heatmap_impl(36500).unwrap();
    assert!(!hm.is_empty());

    // file access
    let files = observer_app_lib::commands::queries::file_access_impl(36500, 20).unwrap();
    assert!(files
        .iter()
        .any(|f| f.path == "/p/beta/loop.rs" && f.access_count == 3));

    // loop warnings
    let warns = observer_app_lib::commands::queries::loop_warnings_impl(36500).unwrap();
    assert!(warns
        .iter()
        .any(|w| w.kind == "repeated_read" && w.session_id == "sess-b"));

    // session detail
    let detail = observer_app_lib::commands::queries::session_detail_impl("sess-a").unwrap();
    assert_eq!(detail.session.session_id, "sess-a");
    assert_eq!(detail.tool_calls.len(), 2);
}

#[test]
fn today_cost_uses_message_time_not_session_start() {
    // Regression: a session that started YESTERDAY has messages TODAY.
    // The "Today" summary number must reflect today's messages, not
    // attribute all of yesterday-session's cost to either bucket.
    let (_tmp, _g) = setup();
    let db_path = observer_core::paths::db_path().unwrap();
    let mut conn = db::open_at(&db_path).unwrap();
    pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

    // Anchor on LOCAL "today" because the SQL groups by date(ts,'localtime').
    // We seed messages at a UTC instant that maps to mid-day local — that way
    // the same UTC timestamp converts to today-local consistently regardless
    // of the machine's offset.
    use chrono::TimeZone;
    let local_now = chrono::Local::now();
    let today_local = local_now.date_naive();
    let yesterday_local = today_local - chrono::Duration::days(1);

    // Pick a UTC instant that's safely on `today_local` for any reasonable
    // offset: 12:00 local → convert to UTC for our seed timestamps.
    let to_utc_ts = |d: chrono::NaiveDate, h: u32, m: u32| -> String {
        let local_dt = chrono::Local
            .from_local_datetime(&d.and_hms_opt(h, m, 0).unwrap())
            .single()
            .unwrap();
        local_dt.with_timezone(&chrono::Utc).to_rfc3339()
    };

    // SessionStart yesterday-local
    insert_raw(
        &conn,
        "SessionStart",
        "long-session",
        &to_utc_ts(yesterday_local, 1, 0),
        serde_json::json!({"cwd": "/p/x"}),
    );
    // One message yesterday-local (should NOT appear in today's bucket)
    insert_raw(
        &conn,
        "Stop",
        "long-session",
        &to_utc_ts(yesterday_local, 1, 1),
        serde_json::json!({
            "message": {"model": "claude-sonnet-4-6",
                        "usage": {"input_tokens": 1000, "output_tokens": 500}}
        }),
    );
    // Many messages today-local (SHOULD appear in today's bucket)
    for i in 0..3 {
        insert_raw(
            &conn,
            "Stop",
            "long-session",
            &to_utc_ts(today_local, 12, i),
            serde_json::json!({
                "message": {"model": "claude-sonnet-4-6",
                            "usage": {"input_tokens": 10000, "output_tokens": 5000}}
            }),
        );
    }
    materialize::materialize_all(&mut conn).unwrap();

    let s = observer_app_lib::commands::queries::summary_impl().unwrap();
    // Yesterday: 1 message of (1000 in + 500 out) at sonnet = 1*3/1e6 + 0.5*15/1e6
    let yesterday_cost = 1.0e3 * 3.0 / 1e6 + 0.5e3 * 15.0 / 1e6;
    // Today: 3 messages of (10000 in + 5000 out) at sonnet
    let today_cost = 3.0 * (10.0e3 * 3.0 / 1e6 + 5.0e3 * 15.0 / 1e6);
    let total = yesterday_cost + today_cost;

    assert!(
        (s.today_cost_usd - today_cost).abs() < 1e-6,
        "today_cost_usd should be {today_cost} (today's 3 messages), got {}",
        s.today_cost_usd
    );
    assert!(
        (s.total_cost_usd - total).abs() < 1e-6,
        "total_cost_usd should still equal all messages = {total}, got {}",
        s.total_cost_usd
    );
    // Daily trend must show TWO days, not one.
    let trend = observer_app_lib::commands::queries::daily_cost_trend_impl(30).unwrap();
    assert!(
        trend.len() >= 2,
        "trend must split the session across day boundary, got {} days",
        trend.len()
    );
}

#[test]
fn project_groups_worktrees_under_their_root() {
    let (_tmp, _g) = setup();
    let db_path = observer_core::paths::db_path().unwrap();
    let mut conn = db::open_at(&db_path).unwrap();
    pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

    // Three sessions: the project root + two worktrees under it.
    let cwds = [
        ("sess-root", "/p/giggle"),
        (
            "sess-wt1",
            "/p/giggle/.claude/worktrees/zealous-tharp-1d1024",
        ),
        (
            "sess-wt2",
            "/p/giggle/.claude/worktrees/unruffled-jennings-f04c81",
        ),
    ];
    for (sid, cwd) in cwds {
        insert_raw(
            &conn,
            "SessionStart",
            sid,
            "2026-05-16T08:00:00Z",
            serde_json::json!({"cwd": cwd}),
        );
        insert_raw(
            &conn,
            "Stop",
            sid,
            "2026-05-16T08:01:00Z",
            serde_json::json!({
                "message": {"model": "claude-sonnet-4-6",
                            "usage": {"input_tokens": 100, "output_tokens": 50}}
            }),
        );
    }
    materialize::materialize_all(&mut conn).unwrap();

    let projects = observer_app_lib::commands::queries::cost_by_project_impl(36500).unwrap();
    let giggle = projects
        .iter()
        .find(|r| r.key == "/p/giggle")
        .expect("worktrees must collapse into /p/giggle");
    // 3 sessions (1 root + 2 worktrees) all roll into /p/giggle
    assert_eq!(giggle.count, 3);
    assert_eq!(giggle.children_count, Some(3));
    // The worktree paths themselves must NOT appear as top-level rows.
    assert!(!projects.iter().any(|r| r.key.contains(".claude/worktrees")));

    let worktrees =
        observer_app_lib::commands::queries::project_worktrees_impl("/p/giggle", 36500).unwrap();
    assert_eq!(worktrees.len(), 3);
    let paths: Vec<&str> = worktrees.iter().map(|r| r.key.as_str()).collect();
    assert!(paths.contains(&"/p/giggle"));
    assert!(paths.contains(&"/p/giggle/.claude/worktrees/zealous-tharp-1d1024"));
    assert!(paths.contains(&"/p/giggle/.claude/worktrees/unruffled-jennings-f04c81"));
}
