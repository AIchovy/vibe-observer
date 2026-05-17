//! Walks ~/.claude/projects/ to find JSONL session files, parses each line,
//! and inserts normalized events into raw_events with dedup-key conflict ignore.

use anyhow::{Context, Result};
use chrono::Utc;
use observer_core::paths;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

use crate::jsonl::{parse_line, NormalizedEvent};

#[derive(Debug, Clone)]
pub struct BackfillReport {
    pub files_scanned: usize,
    pub events_inserted: usize,
    pub lines_failed: usize,
}

/// Progress callback type. Called with (files_done, files_total, events_so_far).
pub type ProgressFn<'a> = &'a (dyn Fn(usize, usize, usize) + Sync);

/// Run a full backfill against ~/.claude/projects/.
pub fn backfill_all(conn: &mut Connection, progress: Option<ProgressFn>) -> Result<BackfillReport> {
    let root = paths::claude_home()?.join("projects");
    if !root.exists() {
        return Ok(BackfillReport {
            files_scanned: 0,
            events_inserted: 0,
            lines_failed: 0,
        });
    }
    let files = list_jsonl_files(&root);
    backfill_files(conn, &files, progress)
}

pub fn list_jsonl_files(root: &Path) -> Vec<PathBuf> {
    WalkDir::new(root)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path().extension().and_then(|s| s.to_str()) == Some("jsonl")
        })
        .map(|e| e.path().to_path_buf())
        .collect()
}

pub fn backfill_files(
    conn: &mut Connection,
    files: &[PathBuf],
    progress: Option<ProgressFn>,
) -> Result<BackfillReport> {
    let mut report = BackfillReport {
        files_scanned: 0,
        events_inserted: 0,
        lines_failed: 0,
    };
    for (i, path) in files.iter().enumerate() {
        let (inserted, failed) = backfill_single(conn, path)?;
        report.events_inserted += inserted;
        report.lines_failed += failed;
        report.files_scanned += 1;
        if let Some(cb) = progress {
            cb(i + 1, files.len(), report.events_inserted);
        }
    }
    // Bump ingest_signal so observer-app's realtime watcher picks up the new
    // rows and triggers materialization + UI refresh. Without this, JSONL
    // backfill writes thousands of raw_events that no one ever materializes.
    if report.events_inserted > 0 {
        bump_ingest_signal(conn)?;
    }
    log_transparency(conn, &report);
    Ok(report)
}

fn bump_ingest_signal(conn: &Connection) -> Result<()> {
    let max_id: i64 = conn
        .query_row("SELECT COALESCE(MAX(id), 0) FROM raw_events", [], |r| {
            r.get(0)
        })
        .unwrap_or(0);
    conn.execute(
        "UPDATE ingest_signal SET last_event_id = ?1, updated_at = ?2 WHERE id = 1",
        params![max_id, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

fn backfill_single(conn: &mut Connection, path: &Path) -> Result<(usize, usize)> {
    let mtime_ns = file_mtime_ns(path)?;

    // Skip if unchanged since last scan.
    let cached: Option<i64> = conn
        .query_row(
            "SELECT file_mtime_ns FROM backfill_state WHERE file_path = ?1",
            params![path.to_string_lossy()],
            |r| r.get(0),
        )
        .ok();
    if let Some(prev) = cached {
        if prev as u128 == mtime_ns {
            return Ok((0, 0));
        }
    }

    let content =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;

    let tx = conn.transaction()?;
    let mut inserted = 0usize;
    let mut failed = 0usize;

    // Synthesize a SessionStart from the filename + first cwd-bearing line.
    // Claude Code's real JSONL has no explicit session_start record, but the
    // filename is the session id and most lines carry `cwd`. Without this,
    // the materializer never learns the project path.
    if let Some(synth) = crate::jsonl::synth_session_start_from_file(path, &content) {
        let mut stmt = tx.prepare(
            "INSERT OR IGNORE INTO raw_events
                (ts, event_type, session_id, source, payload, ingest_ts, dedup_key)
             VALUES (?1, ?2, ?3, 'jsonl', ?4, ?5, ?6)",
        )?;
        if let Ok(rows) = insert_event(&mut stmt, &synth) {
            if rows > 0 {
                inserted += 1;
            }
        }
    }

    {
        let mut stmt = tx.prepare(
            "INSERT OR IGNORE INTO raw_events
                (ts, event_type, session_id, source, payload, ingest_ts, dedup_key)
             VALUES (?1, ?2, ?3, 'jsonl', ?4, ?5, ?6)",
        )?;
        for (lineno, raw) in content.lines().enumerate() {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            match parse_line(trimmed) {
                Ok(events) => {
                    for ev in events {
                        match insert_event(&mut stmt, &ev) {
                            Ok(rows) if rows > 0 => inserted += 1,
                            Ok(_) => {} // duplicate ignored
                            Err(e) => {
                                failed += 1;
                                eprintln!("insert failed at {}:{lineno} : {e}", path.display());
                            }
                        }
                    }
                }
                Err(_) => failed += 1,
            }
        }
    }

    tx.execute(
        "INSERT INTO backfill_state (file_path, file_mtime_ns, scanned_at, events_imported)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(file_path) DO UPDATE SET
            file_mtime_ns = excluded.file_mtime_ns,
            scanned_at = excluded.scanned_at,
            events_imported = backfill_state.events_imported + excluded.events_imported",
        params![
            path.to_string_lossy(),
            mtime_ns as i64,
            Utc::now().to_rfc3339(),
            inserted as i64,
        ],
    )?;

    tx.commit()?;
    Ok((inserted, failed))
}

fn insert_event(stmt: &mut rusqlite::Statement, ev: &NormalizedEvent) -> Result<usize> {
    let rows = stmt.execute(params![
        ev.ts.to_rfc3339(),
        ev.event_type.to_string(),
        ev.session_id,
        serde_json::to_string(&ev.payload)?,
        Utc::now().to_rfc3339(),
        ev.dedup_key,
    ])?;
    Ok(rows)
}

fn file_mtime_ns(path: &Path) -> Result<u128> {
    let meta = std::fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    let mtime = meta.modified()?;
    let dur = mtime.duration_since(std::time::UNIX_EPOCH)?;
    Ok(dur.as_nanos())
}

fn log_transparency(conn: &Connection, report: &BackfillReport) {
    let detail = serde_json::json!({
        "files_scanned": report.files_scanned,
        "events_inserted": report.events_inserted,
        "lines_failed": report.lines_failed,
    });
    let _ = conn.execute(
        "INSERT INTO transparency_log (ts, actor, action, detail, ok, error_msg)
         VALUES (?1, 'ingest', 'backfill', ?2, 1, NULL)",
        params![Utc::now().to_rfc3339(), detail.to_string()],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use observer_core::db;

    fn fixture_jsonl(dir: &Path, session: &str, lines: &[&str]) -> PathBuf {
        let proj = dir.join("proj-abc");
        std::fs::create_dir_all(&proj).unwrap();
        let p = proj.join(format!("{session}.jsonl"));
        std::fs::write(&p, lines.join("\n")).unwrap();
        p
    }

    #[test]
    fn lists_jsonl_files_recursively() {
        let tmp = tempfile::tempdir().unwrap();
        fixture_jsonl(tmp.path(), "s1", &["{}"]);
        fixture_jsonl(tmp.path(), "s2", &["{}"]);
        std::fs::write(tmp.path().join("ignore.txt"), "not jsonl").unwrap();
        let files = list_jsonl_files(tmp.path());
        assert_eq!(files.len(), 2);
    }

    #[test]
    fn backfill_imports_events_and_dedupes_second_run() {
        let tmp = tempfile::tempdir().unwrap();
        let proj_root = tmp.path().join("projects");
        let p = fixture_jsonl(
            &proj_root,
            "s1",
            &[
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"content":[{"type":"tool_use","id":"tu_1","name":"Read","input":{}}]}}"#,
                r#"{"type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:01Z"}"#,
            ],
        );

        let db_path = tmp.path().join("t.db");
        let mut conn = db::open_at(&db_path).unwrap();
        let r1 = backfill_files(&mut conn, std::slice::from_ref(&p), None).unwrap();
        assert_eq!(r1.files_scanned, 1);
        // synth SessionStart + Stop + PostToolUse
        assert_eq!(r1.events_inserted, 3);

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 3);

        // Second run on the same (unchanged) file should be a no-op.
        let r2 = backfill_files(&mut conn, std::slice::from_ref(&p), None).unwrap();
        assert_eq!(r2.events_inserted, 0);
    }

    #[test]
    fn mtime_change_triggers_rescan_with_dedup() {
        let tmp = tempfile::tempdir().unwrap();
        let proj_root = tmp.path().join("projects");
        let p = fixture_jsonl(
            &proj_root,
            "s1",
            &[
                r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"content":[]}}"#,
            ],
        );
        let db_path = tmp.path().join("t.db");
        let mut conn = db::open_at(&db_path).unwrap();
        backfill_files(&mut conn, std::slice::from_ref(&p), None).unwrap();

        // Rewrite file (one duplicate line + one new line) and bump mtime forward.
        std::fs::write(
            &p,
            "{\"type\":\"assistant\",\"sessionId\":\"s1\",\"timestamp\":\"2026-05-15T10:00:00Z\",\"message\":{\"content\":[]}}\n\
             {\"type\":\"assistant\",\"sessionId\":\"s1\",\"timestamp\":\"2026-05-15T10:00:30Z\",\"message\":{\"content\":[]}}\n",
        )
        .unwrap();
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(2);
        filetime::set_file_mtime(&p, filetime::FileTime::from_system_time(later)).ok();

        let r = backfill_files(&mut conn, std::slice::from_ref(&p), None).unwrap();
        // Only the new event is added; the duplicate is ignored via dedup_key.
        assert!(r.events_inserted >= 1);
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
            .unwrap();
        // synth SessionStart (from first scan) + original line + new line = 3
        assert_eq!(total, 3);
    }
}
