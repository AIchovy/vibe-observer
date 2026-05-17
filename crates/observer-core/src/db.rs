use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("migrations/0001_initial.sql")),
    (2, include_str!("migrations/0002_tool_use_id.sql")),
    (
        3,
        include_str!("migrations/0003_reindex_for_user_prompts.sql"),
    ),
    (4, include_str!("migrations/0004_user_settings.sql")),
];

/// Open the SQLite DB at the given path with WAL enabled and migrations applied.
/// Creates the file and parent directories if missing.
pub fn open_at(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating parent {}", parent.display()))?;
    }
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_FULL_MUTEX,
    )
    .with_context(|| format!("opening sqlite at {}", path.display()))?;
    conn.busy_timeout(std::time::Duration::from_secs(10))?;
    // Per-connection settings (must be outside any transaction).
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    apply_migrations(&conn)?;
    Ok(conn)
}

/// Open at the default OS path.
pub fn open_default() -> Result<Connection> {
    open_at(&crate::paths::db_path()?)
}

fn current_user_version(conn: &Connection) -> Result<u32> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    Ok(v as u32)
}

fn set_user_version(conn: &Connection, v: u32) -> Result<()> {
    // PRAGMA user_version doesn't take parameters; inline the literal safely (u32).
    conn.execute_batch(&format!("PRAGMA user_version = {v}"))?;
    Ok(())
}

fn apply_migrations(conn: &Connection) -> Result<()> {
    let target = MIGRATIONS.last().map(|(v, _)| *v).unwrap_or(0);
    // Quick check outside any lock — if up-to-date, return immediately.
    if current_user_version(conn)? >= target {
        return Ok(());
    }
    // Serialize migrations across processes via an IMMEDIATE transaction.
    // BEGIN IMMEDIATE acquires a RESERVED lock so concurrent writers wait.
    conn.execute_batch("BEGIN IMMEDIATE")?;
    let result = (|| -> Result<()> {
        let current = current_user_version(conn)?;
        for (version, sql) in MIGRATIONS {
            if *version > current {
                conn.execute_batch(sql)
                    .with_context(|| format!("applying migration {version}"))?;
                set_user_version(conn, *version)?;
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => {
            conn.execute_batch("COMMIT")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_at_applies_migrations_and_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("test.db");

        let conn = open_at(&db).unwrap();
        let v = current_user_version(&conn).unwrap();
        assert_eq!(v, MIGRATIONS.last().unwrap().0);

        {
            let mut stmt = conn
                .prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
                .unwrap();
            let names: Vec<String> = stmt
                .query_map([], |row| row.get::<_, String>(0))
                .unwrap()
                .filter_map(|r| r.ok())
                .filter(|n| !n.starts_with("sqlite_"))
                .collect();
            for required in [
                "raw_events",
                "sessions",
                "tool_calls",
                "messages",
                "compactions",
                "projects",
                "pricing_models",
                "transparency_log",
                "ingest_signal",
                "materialization_state",
                "backfill_state",
                "user_settings",
            ] {
                assert!(
                    names.contains(&required.to_string()),
                    "missing table: {required}"
                );
            }
        }

        drop(conn);
        let conn2 = open_at(&db).unwrap();
        let v2 = current_user_version(&conn2).unwrap();
        assert_eq!(v2, MIGRATIONS.last().unwrap().0);
    }

    #[test]
    fn ingest_signal_seed_row_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("test.db");
        let conn = open_at(&db).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM ingest_signal WHERE id=1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(count, 1);
    }
}
