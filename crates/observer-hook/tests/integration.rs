//! Integration tests that run the actual observer-hook binary as a subprocess.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn binary_path() -> PathBuf {
    let exe = env!("CARGO_BIN_EXE_observer-hook");
    PathBuf::from(exe)
}

fn run_hook(home: &std::path::Path, event_type: &str, stdin_json: &str) -> std::process::Output {
    let mut child = Command::new(binary_path())
        .arg(event_type)
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn observer-hook");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin.write_all(stdin_json.as_bytes()).unwrap();
    }
    child.wait_with_output().expect("wait")
}

fn open_db(home: &std::path::Path) -> rusqlite::Connection {
    let path = home.join("Library/Application Support/VibeObserver/observer.db");
    observer_core::db::open_at(&path).unwrap()
}

#[test]
fn happy_path_post_tool_use_inserts_row() {
    let tmp = tempfile::tempdir().unwrap();
    let payload =
        r#"{"session_id":"sess-1","timestamp":"2026-05-15T10:00:00Z","tool_name":"Read"}"#;

    let out = run_hook(tmp.path(), "PostToolUse", payload);
    assert_eq!(out.status.code(), Some(0));

    let conn = open_db(tmp.path());
    let (event_type, session_id, source, ts): (String, Option<String>, String, String) = conn
        .query_row(
            "SELECT event_type, session_id, source, ts FROM raw_events ORDER BY id DESC LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap();
    assert_eq!(event_type, "PostToolUse");
    assert_eq!(session_id.as_deref(), Some("sess-1"));
    assert_eq!(source, "hook");
    assert!(ts.starts_with("2026-05-15T10:00:00"));
}

#[test]
fn invalid_event_type_exits_zero_and_does_not_insert() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run_hook(tmp.path(), "TotallyBogus", r#"{"x":1}"#);
    assert_eq!(out.status.code(), Some(0));

    let db_path = tmp
        .path()
        .join("Library/Application Support/VibeObserver/observer.db");
    if db_path.exists() {
        let conn = observer_core::db::open_at(&db_path).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 0);
    }
}

#[test]
fn invalid_json_exits_zero_and_logs() {
    let tmp = tempfile::tempdir().unwrap();
    let out = run_hook(tmp.path(), "PostToolUse", "not-json");
    assert_eq!(out.status.code(), Some(0));

    let log = tmp.path().join("Library/Logs/VibeObserver/hook.log");
    assert!(log.exists(), "hook.log should be created on failure");
    let content = std::fs::read_to_string(&log).unwrap();
    assert!(content.contains("hook failed"));
}

#[test]
fn concurrent_writes_all_succeed() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().to_path_buf();
    let handles: Vec<_> = (0..20)
        .map(|i| {
            let home = home.clone();
            std::thread::spawn(move || {
                let payload =
                    format!(r#"{{"session_id":"sess-{i}","timestamp":"2026-05-15T10:00:00Z"}}"#);
                let out = run_hook(&home, "PostToolUse", &payload);
                assert_eq!(out.status.code(), Some(0));
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }

    let conn = open_db(&home);
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 20);
}

#[test]
fn ingest_signal_updated_after_insert() {
    let tmp = tempfile::tempdir().unwrap();
    let payload = r#"{"session_id":"sess-x","timestamp":"2026-05-15T10:00:00Z"}"#;
    run_hook(tmp.path(), "SessionStart", payload);

    let conn = open_db(tmp.path());
    let last: i64 = conn
        .query_row(
            "SELECT last_event_id FROM ingest_signal WHERE id=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(last > 0);
}
