# Claude Code Observer — Phase 1 Plan 1: Foundation (Backend Ingestion)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the Rust backend that ingests Claude Code hook events (real-time) and JSONL transcripts (historical backfill) into a local SQLite database, plus a CLI tool to verify the data. No UI in this plan.

**Architecture:** Cargo workspace with 3 crates: `observer-core` (shared schema/types/pricing), `observer-hook` (small standalone binary invoked per hook event), `observer-ingest` (library for JSONL backfill and materialization, plus an `observer-debug` CLI binary). All data flows through one SQLite file in WAL mode: `~/Library/Application Support/VibeObserver/observer.db`.

**Tech Stack:** Rust 1.78+, rusqlite 0.31 (bundled SQLite), serde/serde_json, chrono, anyhow/thiserror, sha2, walkdir, tempfile (tests), clap (CLI).

**Scope handoff:** Plan 2 will add the Tauri app + onboarding/settings.json install + transparency panel. Plan 3 will add the React Dashboard UI + macOS packaging.

---

## Task 1: Workspace bootstrap

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `rust-toolchain.toml`
- Create: `.gitignore`
- Create: `crates/observer-core/Cargo.toml`
- Create: `crates/observer-core/src/lib.rs`
- Create: `crates/observer-hook/Cargo.toml`
- Create: `crates/observer-hook/src/main.rs`
- Create: `crates/observer-ingest/Cargo.toml`
- Create: `crates/observer-ingest/src/lib.rs`
- Create: `crates/observer-ingest/src/bin/observer-debug.rs`

- [ ] **Step 1: Write workspace `Cargo.toml`**

```toml
[workspace]
members = ["crates/observer-core", "crates/observer-hook", "crates/observer-ingest"]
resolver = "2"

[workspace.package]
version = "0.1.0"
edition = "2021"
authors = ["Vibe Observer Contributors"]
license = "Proprietary"

[workspace.dependencies]
anyhow = "1"
thiserror = "1"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
chrono = { version = "0.4", features = ["serde", "clock"] }
rusqlite = { version = "0.31", features = ["bundled", "chrono"] }
sha2 = "0.10"
walkdir = "2"
clap = { version = "4", features = ["derive"] }
tempfile = "3"
once_cell = "1"

[profile.release]
opt-level = 3
lto = "thin"
strip = "symbols"
codegen-units = 1
```

- [ ] **Step 2: Write `rust-toolchain.toml`**

```toml
[toolchain]
channel = "stable"
components = ["rustfmt", "clippy"]
```

- [ ] **Step 3: Write `.gitignore`**

```gitignore
target/
**/*.rs.bk
*.db
*.db-wal
*.db-shm
.DS_Store
node_modules/
dist/
.vite/
```

- [ ] **Step 4: Write `crates/observer-core/Cargo.toml`**

```toml
[package]
name = "observer-core"
version.workspace = true
edition.workspace = true

[dependencies]
anyhow.workspace = true
thiserror.workspace = true
serde.workspace = true
serde_json.workspace = true
chrono.workspace = true
rusqlite.workspace = true
sha2.workspace = true
once_cell.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 5: Write `crates/observer-core/src/lib.rs`**

```rust
//! observer-core: shared types, SQLite schema, and pricing for VibeObserver.
//!
//! No I/O happens here at module scope. All callers open their own connections
//! via `db::open_default()` or `db::open_at()`.

pub mod db;
pub mod events;
pub mod paths;
pub mod pricing;
```

(The `pub use events::EventType;` re-export is added in Task 2, once the type exists.)

- [ ] **Step 6: Write `crates/observer-hook/Cargo.toml`**

```toml
[package]
name = "observer-hook"
version.workspace = true
edition.workspace = true

[[bin]]
name = "observer-hook"
path = "src/main.rs"

[dependencies]
observer-core = { path = "../observer-core" }
anyhow.workspace = true
serde.workspace = true
serde_json.workspace = true
chrono.workspace = true
rusqlite.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 7: Write `crates/observer-hook/src/main.rs`**

```rust
fn main() {
    // Filled out in Task 5+. Placeholder so the workspace builds.
    std::process::exit(0);
}
```

- [ ] **Step 8: Write `crates/observer-ingest/Cargo.toml`**

```toml
[package]
name = "observer-ingest"
version.workspace = true
edition.workspace = true

[lib]
name = "observer_ingest"
path = "src/lib.rs"

[[bin]]
name = "observer-debug"
path = "src/bin/observer-debug.rs"

[dependencies]
observer-core = { path = "../observer-core" }
anyhow.workspace = true
thiserror.workspace = true
serde.workspace = true
serde_json.workspace = true
chrono.workspace = true
rusqlite.workspace = true
sha2.workspace = true
walkdir.workspace = true
clap.workspace = true

[dev-dependencies]
tempfile.workspace = true
```

- [ ] **Step 9: Write `crates/observer-ingest/src/lib.rs`**

```rust
//! observer-ingest: JSONL backfill + materialization for VibeObserver.

pub mod jsonl;
pub mod materialize;
pub mod scanner;
```

- [ ] **Step 10: Write `crates/observer-ingest/src/bin/observer-debug.rs`**

```rust
fn main() {
    // Filled out in Task 12. Placeholder so the workspace builds.
    println!("observer-debug placeholder");
}
```

Note: at this point the three `pub mod` lines reference files that don't exist yet. Create empty stubs so cargo build passes:

```bash
mkdir -p crates/observer-core/src
mkdir -p crates/observer-ingest/src
touch crates/observer-core/src/db.rs
touch crates/observer-core/src/events.rs
touch crates/observer-core/src/paths.rs
touch crates/observer-core/src/pricing.rs
touch crates/observer-ingest/src/jsonl.rs
touch crates/observer-ingest/src/materialize.rs
touch crates/observer-ingest/src/scanner.rs
```

- [ ] **Step 11: Verify build**

Run: `cargo build --workspace`
Expected: `Finished dev` with three binaries/libs, no errors.

- [ ] **Step 12: Commit**

```bash
git add Cargo.toml rust-toolchain.toml .gitignore crates/
git commit -m "chore: bootstrap Cargo workspace with three crates"
```

---

## Task 2: observer-core — event types & paths

**Files:**
- Modify: `crates/observer-core/src/events.rs`
- Modify: `crates/observer-core/src/paths.rs`
- Test: `crates/observer-core/src/events.rs` (inline `#[cfg(test)]`)

- [ ] **Step 1: Write failing test in `events.rs`**

```rust
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum EventType {
    SessionStart,
    SessionEnd,
    PreToolUse,
    PostToolUse,
    Stop,
    PreCompact,
    PostCompact,
    CwdChanged,
    FileChanged,
    Notification,
}

impl fmt::Display for EventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            EventType::SessionStart => "SessionStart",
            EventType::SessionEnd => "SessionEnd",
            EventType::PreToolUse => "PreToolUse",
            EventType::PostToolUse => "PostToolUse",
            EventType::Stop => "Stop",
            EventType::PreCompact => "PreCompact",
            EventType::PostCompact => "PostCompact",
            EventType::CwdChanged => "CwdChanged",
            EventType::FileChanged => "FileChanged",
            EventType::Notification => "Notification",
        })
    }
}

impl FromStr for EventType {
    type Err = anyhow::Error;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(match s {
            "SessionStart" => EventType::SessionStart,
            "SessionEnd" => EventType::SessionEnd,
            "PreToolUse" => EventType::PreToolUse,
            "PostToolUse" => EventType::PostToolUse,
            "Stop" => EventType::Stop,
            "PreCompact" => EventType::PreCompact,
            "PostCompact" => EventType::PostCompact,
            "CwdChanged" => EventType::CwdChanged,
            "FileChanged" => EventType::FileChanged,
            "Notification" => EventType::Notification,
            other => anyhow::bail!("unknown event type: {other}"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_type_round_trip_through_string() {
        for et in [
            EventType::SessionStart,
            EventType::PostToolUse,
            EventType::PreCompact,
            EventType::Notification,
        ] {
            let s = et.to_string();
            let parsed: EventType = s.parse().unwrap();
            assert_eq!(parsed, et);
        }
    }

    #[test]
    fn unknown_event_type_errors() {
        let r: Result<EventType, _> = "DefinitelyNotAnEvent".parse();
        assert!(r.is_err());
    }
}
```

- [ ] **Step 2: Run test**

Run: `cargo test -p observer-core --lib`
Expected: 2 tests pass.

- [ ] **Step 3: Write `paths.rs`**

```rust
use anyhow::{Context, Result};
use std::path::PathBuf;

/// Resolves the VibeObserver application support directory on macOS:
/// `$HOME/Library/Application Support/VibeObserver/`.
/// Creates it if missing.
pub fn app_support_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME env var not set")?;
    let dir = PathBuf::from(home)
        .join("Library")
        .join("Application Support")
        .join("VibeObserver");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// Path to the main SQLite database file.
pub fn db_path() -> Result<PathBuf> {
    Ok(app_support_dir()?.join("observer.db"))
}

/// `~/Library/Logs/VibeObserver/` — hook error log lives here.
pub fn log_dir() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME env var not set")?;
    let dir = PathBuf::from(home)
        .join("Library")
        .join("Logs")
        .join("VibeObserver");
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// `~/.claude/` — Claude Code's config root (caller verifies existence).
pub fn claude_home() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").context("HOME env var not set")?;
    Ok(PathBuf::from(home).join(".claude"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_support_dir_creates_path() {
        // Override HOME to a tempdir so we don't pollute real ~/Library.
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", tmp.path());
        let p = app_support_dir().unwrap();
        assert!(p.exists());
        assert!(p.ends_with("Library/Application Support/VibeObserver"));
    }
}
```

- [ ] **Step 4: Verify**

Run: `cargo test -p observer-core --lib`
Expected: 3 tests pass.

- [ ] **Step 5: Commit**

```bash
git add crates/observer-core/src/events.rs crates/observer-core/src/paths.rs
git commit -m "feat(core): event types and platform paths"
```

---

## Task 3: observer-core — SQLite schema & migrations

**Files:**
- Modify: `crates/observer-core/src/db.rs`
- Create: `crates/observer-core/src/migrations/0001_initial.sql`

- [ ] **Step 1: Write migration SQL**

Create `crates/observer-core/src/migrations/0001_initial.sql`:

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;

CREATE TABLE raw_events (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts          TEXT    NOT NULL,
    event_type  TEXT    NOT NULL,
    session_id  TEXT,
    source      TEXT    NOT NULL,
    payload     TEXT    NOT NULL,
    ingest_ts   TEXT    NOT NULL,
    dedup_key   TEXT    UNIQUE
);
CREATE INDEX idx_raw_events_session ON raw_events(session_id);
CREATE INDEX idx_raw_events_ts ON raw_events(ts);
CREATE INDEX idx_raw_events_type ON raw_events(event_type);

CREATE TABLE sessions (
    session_id          TEXT PRIMARY KEY,
    project_path        TEXT,
    started_at          TEXT NOT NULL,
    ended_at            TEXT,
    model               TEXT,
    input_tokens        INTEGER NOT NULL DEFAULT 0,
    output_tokens       INTEGER NOT NULL DEFAULT 0,
    cache_read_tokens   INTEGER NOT NULL DEFAULT 0,
    cache_write_tokens  INTEGER NOT NULL DEFAULT 0,
    cost_usd            REAL    NOT NULL DEFAULT 0,
    tool_call_count     INTEGER NOT NULL DEFAULT 0,
    compact_count       INTEGER NOT NULL DEFAULT 0,
    file_changes        INTEGER NOT NULL DEFAULT 0,
    context_peak_pct    REAL,
    materialized_at     TEXT NOT NULL
);
CREATE INDEX idx_sessions_project ON sessions(project_path);
CREATE INDEX idx_sessions_started ON sessions(started_at);

CREATE TABLE tool_calls (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id      TEXT NOT NULL,
    seq             INTEGER NOT NULL,
    tool_name       TEXT NOT NULL,
    started_at      TEXT NOT NULL,
    duration_ms     INTEGER,
    input_summary   TEXT,
    success         INTEGER,
    raw_event_id    INTEGER REFERENCES raw_events(id),
    UNIQUE(session_id, seq)
);
CREATE INDEX idx_tool_calls_session ON tool_calls(session_id);
CREATE INDEX idx_tool_calls_tool ON tool_calls(tool_name);

CREATE TABLE messages (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id          TEXT NOT NULL,
    seq                 INTEGER NOT NULL,
    ts                  TEXT NOT NULL,
    model               TEXT NOT NULL,
    input_tokens        INTEGER,
    output_tokens       INTEGER,
    cache_read_tokens   INTEGER,
    cache_write_tokens  INTEGER,
    latency_ms          INTEGER,
    cost_usd            REAL,
    UNIQUE(session_id, seq)
);
CREATE INDEX idx_messages_session ON messages(session_id);

CREATE TABLE compactions (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    session_id      TEXT NOT NULL,
    ts              TEXT NOT NULL,
    tokens_before   INTEGER,
    tokens_after    INTEGER,
    raw_event_id    INTEGER REFERENCES raw_events(id)
);
CREATE INDEX idx_compactions_session ON compactions(session_id);

CREATE TABLE projects (
    path            TEXT PRIMARY KEY,
    display_name    TEXT,
    first_seen      TEXT NOT NULL,
    last_seen       TEXT NOT NULL
);

CREATE TABLE pricing_models (
    model_id                TEXT NOT NULL,
    valid_from              TEXT NOT NULL,
    input_per_mtok          REAL NOT NULL,
    output_per_mtok         REAL NOT NULL,
    cache_read_per_mtok     REAL NOT NULL,
    cache_write_per_mtok    REAL NOT NULL,
    PRIMARY KEY (model_id, valid_from)
);

CREATE TABLE transparency_log (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    ts          TEXT NOT NULL,
    actor       TEXT NOT NULL,
    action      TEXT NOT NULL,
    detail      TEXT,
    ok          INTEGER NOT NULL,
    error_msg   TEXT
);

CREATE TABLE ingest_signal (
    id              INTEGER PRIMARY KEY CHECK (id = 1),
    last_event_id   INTEGER NOT NULL DEFAULT 0,
    updated_at      TEXT NOT NULL
);
INSERT INTO ingest_signal (id, last_event_id, updated_at) VALUES (1, 0, '1970-01-01T00:00:00Z');

CREATE TABLE materialization_state (
    id                          INTEGER PRIMARY KEY CHECK (id = 1),
    last_materialized_event_id  INTEGER NOT NULL DEFAULT 0
);
INSERT INTO materialization_state (id, last_materialized_event_id) VALUES (1, 0);

CREATE TABLE backfill_state (
    file_path       TEXT PRIMARY KEY,
    file_mtime_ns   INTEGER NOT NULL,
    scanned_at      TEXT NOT NULL,
    events_imported INTEGER NOT NULL
);
```

- [ ] **Step 2: Write `db.rs` with embedded migrations and `open_at`**

```rust
use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("migrations/0001_initial.sql")),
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
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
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
    let current = current_user_version(conn)?;
    for (version, sql) in MIGRATIONS {
        if *version > current {
            conn.execute_batch(sql)
                .with_context(|| format!("applying migration {version}"))?;
            set_user_version(conn, *version)?;
        }
    }
    Ok(())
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
        assert_eq!(v, 1);

        // Verify tables exist.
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
        ] {
            assert!(names.contains(&required.to_string()), "missing table: {required}");
        }

        drop(conn);
        // Re-open should not re-run migrations.
        let conn2 = open_at(&db).unwrap();
        let v2 = current_user_version(&conn2).unwrap();
        assert_eq!(v2, 1);
    }

    #[test]
    fn ingest_signal_seed_row_exists() {
        let tmp = tempfile::tempdir().unwrap();
        let db = tmp.path().join("test.db");
        let conn = open_at(&db).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM ingest_signal WHERE id=1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
```

- [ ] **Step 3: Verify**

Run: `cargo test -p observer-core --lib`
Expected: 5 tests pass (3 existing + 2 new db tests).

- [ ] **Step 4: Commit**

```bash
git add crates/observer-core/src/db.rs crates/observer-core/src/migrations/
git commit -m "feat(core): SQLite schema and migration runner"
```

---

## Task 4: observer-core — pricing module

**Files:**
- Modify: `crates/observer-core/src/pricing.rs`
- Create: `crates/observer-core/src/pricing.json` (embedded)

- [ ] **Step 1: Write `pricing.json`** (illustrative values; revise from Anthropic price page before release)

Create `crates/observer-core/src/pricing.json`:

```json
{
  "version": "2026-05-15",
  "models": [
    {
      "model_id": "claude-opus-4-7",
      "valid_from": "2026-01-01",
      "input_per_mtok": 15.0,
      "output_per_mtok": 75.0,
      "cache_read_per_mtok": 1.5,
      "cache_write_per_mtok": 18.75
    },
    {
      "model_id": "claude-sonnet-4-6",
      "valid_from": "2025-09-01",
      "input_per_mtok": 3.0,
      "output_per_mtok": 15.0,
      "cache_read_per_mtok": 0.3,
      "cache_write_per_mtok": 3.75
    },
    {
      "model_id": "claude-haiku-4-5",
      "valid_from": "2025-10-01",
      "input_per_mtok": 0.8,
      "output_per_mtok": 4.0,
      "cache_read_per_mtok": 0.08,
      "cache_write_per_mtok": 1.0
    }
  ]
}
```

- [ ] **Step 2: Write `pricing.rs`**

```rust
use anyhow::{Context, Result};
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const EMBEDDED_PRICING: &str = include_str!("pricing.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingFile {
    pub version: String,
    pub models: Vec<ModelPrice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPrice {
    pub model_id: String,
    pub valid_from: NaiveDate,
    pub input_per_mtok: f64,
    pub output_per_mtok: f64,
    pub cache_read_per_mtok: f64,
    pub cache_write_per_mtok: f64,
}

/// Load the embedded pricing file (always succeeds for valid bundle).
pub fn embedded() -> Result<PricingFile> {
    serde_json::from_str(EMBEDDED_PRICING).context("parsing embedded pricing.json")
}

/// Sync the given pricing into the `pricing_models` table (idempotent upsert).
pub fn sync_into_db(conn: &Connection, pricing: &PricingFile) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut count = 0usize;
    for m in &pricing.models {
        tx.execute(
            "INSERT INTO pricing_models
                (model_id, valid_from, input_per_mtok, output_per_mtok,
                 cache_read_per_mtok, cache_write_per_mtok)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(model_id, valid_from) DO UPDATE SET
                 input_per_mtok = excluded.input_per_mtok,
                 output_per_mtok = excluded.output_per_mtok,
                 cache_read_per_mtok = excluded.cache_read_per_mtok,
                 cache_write_per_mtok = excluded.cache_write_per_mtok",
            params![
                m.model_id,
                m.valid_from.to_string(),
                m.input_per_mtok,
                m.output_per_mtok,
                m.cache_read_per_mtok,
                m.cache_write_per_mtok,
            ],
        )?;
        count += 1;
    }
    tx.commit()?;
    Ok(count)
}

/// Compute USD cost given token usage and a model+date. Picks the latest pricing
/// row with `valid_from <= as_of_date`. Returns 0.0 if no pricing row matches
/// (unknown model — surface upstream rather than guess).
pub fn cost_usd(
    conn: &Connection,
    model_id: &str,
    as_of_date: NaiveDate,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
) -> Result<f64> {
    let row: Option<(f64, f64, f64, f64)> = conn
        .query_row(
            "SELECT input_per_mtok, output_per_mtok, cache_read_per_mtok, cache_write_per_mtok
             FROM pricing_models
             WHERE model_id = ?1 AND valid_from <= ?2
             ORDER BY valid_from DESC LIMIT 1",
            params![model_id, as_of_date.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();

    let Some((inp, out, cr, cw)) = row else {
        return Ok(0.0);
    };
    let cost = (input_tokens as f64) * inp / 1_000_000.0
        + (output_tokens as f64) * out / 1_000_000.0
        + (cache_read_tokens as f64) * cr / 1_000_000.0
        + (cache_write_tokens as f64) * cw / 1_000_000.0;
    Ok(cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn open() -> rusqlite::Connection {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("t.db");
        // Leak the tempdir to keep the file alive for the test duration.
        std::mem::forget(tmp);
        db::open_at(&db_path).unwrap()
    }

    #[test]
    fn embedded_parses() {
        let p = embedded().unwrap();
        assert!(p.models.iter().any(|m| m.model_id == "claude-opus-4-7"));
    }

    #[test]
    fn sync_is_idempotent() {
        let conn = open();
        let pricing = embedded().unwrap();
        let n1 = sync_into_db(&conn, &pricing).unwrap();
        let n2 = sync_into_db(&conn, &pricing).unwrap();
        assert_eq!(n1, n2);

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM pricing_models", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count as usize, pricing.models.len());
    }

    #[test]
    fn cost_uses_pricing_valid_at_date() {
        let conn = open();
        sync_into_db(&conn, &embedded().unwrap()).unwrap();
        // 1M input tokens of opus-4-7 = 15.0 USD per embedded pricing.
        let c = cost_usd(
            &conn,
            "claude-opus-4-7",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            1_000_000, 0, 0, 0,
        )
        .unwrap();
        assert!((c - 15.0).abs() < 1e-9);
    }

    #[test]
    fn unknown_model_costs_zero() {
        let conn = open();
        sync_into_db(&conn, &embedded().unwrap()).unwrap();
        let c = cost_usd(
            &conn,
            "claude-imaginary-9000",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            10_000_000, 0, 0, 0,
        )
        .unwrap();
        assert_eq!(c, 0.0);
    }
}
```

- [ ] **Step 3: Verify**

Run: `cargo test -p observer-core --lib`
Expected: 9 tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/observer-core/src/pricing.rs crates/observer-core/src/pricing.json
git commit -m "feat(core): pricing module with embedded JSON and cost calculator"
```

---

## Task 5: observer-hook — stdin reader and event dispatcher

**Files:**
- Modify: `crates/observer-hook/src/main.rs`

- [ ] **Step 1: Write `main.rs` (full binary)**

```rust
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
        log_err(&format!("hook failed: {e:#}"));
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
    log_transparency(&conn, event_type, session_id.as_deref(), true, None);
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
    // Try common shapes: top-level "session_id" or "sessionId".
    for key in ["session_id", "sessionId"] {
        if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
            return Some(s.to_string());
        }
    }
    None
}

fn extract_ts(v: &serde_json::Value) -> chrono::DateTime<chrono::Utc> {
    // Try common shapes; fall back to now().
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
    let last_id: i64 = conn.query_row(
        "SELECT MAX(id) FROM raw_events",
        [],
        |r| r.get::<_, Option<i64>>(0).map(|v| v.unwrap_or(0)),
    )?;
    conn.execute(
        "UPDATE ingest_signal SET last_event_id = ?1, updated_at = ?2 WHERE id = 1",
        params![last_id, Utc::now().to_rfc3339()],
    )?;
    Ok(())
}

fn log_transparency(
    conn: &Connection,
    event_type: EventType,
    session_id: Option<&str>,
    ok: bool,
    err: Option<&str>,
) {
    let detail = serde_json::json!({
        "event_type": event_type.to_string(),
        "session_id": session_id,
    });
    let _ = conn.execute(
        "INSERT INTO transparency_log (ts, actor, action, detail, ok, error_msg)
         VALUES (?1, 'hook', 'insert_raw_event', ?2, ?3, ?4)",
        params![
            Utc::now().to_rfc3339(),
            detail.to_string(),
            if ok { 1 } else { 0 },
            err,
        ],
    );
}

fn log_err(msg: &str) {
    // Best-effort, never panic.
    let Ok(log_dir) = paths::log_dir() else { return; };
    let path = log_dir.join("hook.log");
    use std::io::Write;
    let line = format!("[{}] {msg}\n", Utc::now().to_rfc3339());
    let _ = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&path)
        .and_then(|mut f| f.write_all(line.as_bytes()));
}
```

- [ ] **Step 2: Build to verify it compiles**

Run: `cargo build -p observer-hook`
Expected: builds clean.

- [ ] **Step 3: Commit**

```bash
git add crates/observer-hook/src/main.rs
git commit -m "feat(hook): stdin reader, event parsing, raw_events insert, never-fail exit"
```

---

## Task 6: observer-hook — integration tests

**Files:**
- Create: `crates/observer-hook/tests/integration.rs`

- [ ] **Step 1: Write test file**

```rust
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
    let path = home
        .join("Library/Application Support/VibeObserver/observer.db");
    observer_core::db::open_at(&path).unwrap()
}

#[test]
fn happy_path_post_tool_use_inserts_row() {
    let tmp = tempfile::tempdir().unwrap();
    let payload = r#"{"session_id":"sess-1","timestamp":"2026-05-15T10:00:00Z","tool_name":"Read"}"#;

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

    // DB may or may not exist; if it does, the row count is 0.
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
                let payload = format!(
                    r#"{{"session_id":"sess-{i}","timestamp":"2026-05-15T10:00:00Z"}}"#
                );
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
```

- [ ] **Step 2: Run tests**

Run: `cargo test -p observer-hook`
Expected: 5 tests pass.

- [ ] **Step 3: Commit**

```bash
git add crates/observer-hook/tests/integration.rs
git commit -m "test(hook): integration tests for happy path, errors, concurrency"
```

---

## Task 7: observer-ingest — JSONL parser

**Files:**
- Modify: `crates/observer-ingest/src/jsonl.rs`

- [ ] **Step 1: Write parser**

```rust
//! Parser for Claude Code's per-session JSONL transcripts.
//! Each line is a JSON object; we map the subset we care about to raw events
//! in the canonical schema.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use observer_core::events::EventType;
use serde::Deserialize;
use sha2::{Digest, Sha256};

/// A normalized event ready to be inserted into `raw_events`.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizedEvent {
    pub event_type: EventType,
    pub session_id: Option<String>,
    pub ts: DateTime<Utc>,
    pub payload: serde_json::Value,
    pub dedup_key: String,
}

#[derive(Debug, Deserialize)]
struct JsonlLineRaw {
    #[serde(rename = "type")]
    type_: Option<String>,
    #[serde(rename = "sessionId", alias = "session_id")]
    session_id: Option<String>,
    #[serde(rename = "timestamp", alias = "ts")]
    timestamp: Option<String>,
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

/// Parse one JSONL line into 0..N normalized events.
/// Some JSONL lines (e.g. user messages without usage) yield no events.
pub fn parse_line(line: &str) -> Result<Vec<NormalizedEvent>> {
    let raw: JsonlLineRaw =
        serde_json::from_str(line).context("invalid JSON line")?;
    let session_id = raw.session_id.clone();
    let ts = raw
        .timestamp
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|t| t.with_timezone(&Utc))
        .unwrap_or_else(Utc::now);

    let mut out = Vec::new();
    match raw.type_.as_deref() {
        Some("session_start") | Some("meta") => {
            out.push(make_event(EventType::SessionStart, &session_id, ts, line));
        }
        Some("assistant") => {
            // The assistant message itself is a "Stop" event (one assistant turn ended).
            // Any embedded tool_use blocks each become a PostToolUse event.
            out.push(make_event(EventType::Stop, &session_id, ts, line));
            for tool in extract_tool_uses(&raw.rest) {
                out.push(make_event_with_payload(
                    EventType::PostToolUse,
                    &session_id,
                    ts,
                    &tool,
                ));
            }
        }
        Some("summary") | Some("compact") => {
            out.push(make_event(EventType::PostCompact, &session_id, ts, line));
        }
        Some("user") | Some("tool_result") | None => {
            // ignore — not useful for cost/behavior analysis
        }
        Some(_) => {
            // unknown but non-fatal; ignore
        }
    }
    Ok(out)
}

fn make_event(
    event_type: EventType,
    session_id: &Option<String>,
    ts: DateTime<Utc>,
    raw_line: &str,
) -> NormalizedEvent {
    let payload: serde_json::Value =
        serde_json::from_str(raw_line).unwrap_or(serde_json::Value::Null);
    make_event_with_payload(event_type, session_id, ts, &payload)
}

fn make_event_with_payload(
    event_type: EventType,
    session_id: &Option<String>,
    ts: DateTime<Utc>,
    payload: &serde_json::Value,
) -> NormalizedEvent {
    let dedup_key = compute_dedup_key(session_id.as_deref(), ts, event_type, payload);
    NormalizedEvent {
        event_type,
        session_id: session_id.clone(),
        ts,
        payload: payload.clone(),
        dedup_key,
    }
}

fn compute_dedup_key(
    session_id: Option<&str>,
    ts: DateTime<Utc>,
    event_type: EventType,
    payload: &serde_json::Value,
) -> String {
    let mut h = Sha256::new();
    h.update(session_id.unwrap_or("_").as_bytes());
    h.update(b"\0");
    h.update(ts.to_rfc3339().as_bytes());
    h.update(b"\0");
    h.update(event_type.to_string().as_bytes());
    h.update(b"\0");
    // Include a fingerprint of the payload so that two events at the same ts
    // (e.g. multiple tool_use blocks in one assistant turn) get distinct keys.
    if let Some(id) = payload.get("id").and_then(|v| v.as_str()) {
        h.update(id.as_bytes());
    } else {
        h.update(payload.to_string().as_bytes());
    }
    let digest = h.finalize();
    hex::encode(&digest[..8]) // 16 hex chars
}

fn extract_tool_uses(rest: &serde_json::Map<String, serde_json::Value>) -> Vec<serde_json::Value> {
    // Assistant messages have a `message.content` array with tool_use blocks.
    let Some(msg) = rest.get("message") else { return vec![]; };
    let Some(content) = msg.get("content").and_then(|v| v.as_array()) else { return vec![]; };
    content
        .iter()
        .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_use"))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_user_line_yields_nothing() {
        let line = r#"{"type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z"}"#;
        let evts = parse_line(line).unwrap();
        assert!(evts.is_empty());
    }

    #[test]
    fn parse_assistant_yields_stop_plus_tool_uses() {
        let line = r#"{
            "type":"assistant",
            "sessionId":"s1",
            "timestamp":"2026-05-15T10:00:00Z",
            "message":{"content":[
                {"type":"text","text":"hi"},
                {"type":"tool_use","id":"tu_1","name":"Read","input":{}},
                {"type":"tool_use","id":"tu_2","name":"Bash","input":{}}
            ]}
        }"#;
        let evts = parse_line(line).unwrap();
        assert_eq!(evts.len(), 3);
        assert_eq!(evts[0].event_type, EventType::Stop);
        assert_eq!(evts[1].event_type, EventType::PostToolUse);
        assert_eq!(evts[2].event_type, EventType::PostToolUse);
        // Distinct dedup keys.
        assert_ne!(evts[1].dedup_key, evts[2].dedup_key);
    }

    #[test]
    fn dedup_key_is_stable() {
        let line = r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"content":[]}}"#;
        let k1 = parse_line(line).unwrap()[0].dedup_key.clone();
        let k2 = parse_line(line).unwrap()[0].dedup_key.clone();
        assert_eq!(k1, k2);
    }

    #[test]
    fn invalid_line_errors() {
        assert!(parse_line("not-json").is_err());
    }
}
```

- [ ] **Step 2: Add `hex` dependency to ingest crate**

Edit `crates/observer-ingest/Cargo.toml`, add under `[dependencies]`:

```toml
hex = "0.4"
```

- [ ] **Step 3: Verify**

Run: `cargo test -p observer-ingest --lib`
Expected: 4 tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/observer-ingest/src/jsonl.rs crates/observer-ingest/Cargo.toml
git commit -m "feat(ingest): JSONL line parser with event normalization"
```

---

## Task 8: observer-ingest — directory scanner & backfill

**Files:**
- Modify: `crates/observer-ingest/src/scanner.rs`

- [ ] **Step 1: Write scanner**

```rust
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
    log_transparency(conn, &report);
    Ok(report)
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
                        if let Err(e) = insert_event(&mut stmt, &ev) {
                            failed += 1;
                            eprintln!("insert failed at {}:{lineno} : {e}", path.display());
                        } else {
                            inserted += 1;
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

fn insert_event(stmt: &mut rusqlite::Statement, ev: &NormalizedEvent) -> Result<()> {
    stmt.execute(params![
        ev.ts.to_rfc3339(),
        ev.event_type.to_string(),
        ev.session_id,
        serde_json::to_string(&ev.payload)?,
        Utc::now().to_rfc3339(),
        ev.dedup_key,
    ])?;
    Ok(())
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
        let p = fixture_jsonl(&proj_root, "s1", &[
            r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"content":[{"type":"tool_use","id":"tu_1","name":"Read","input":{}}]}}"#,
            r#"{"type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:01Z"}"#,
        ]);

        let db_path = tmp.path().join("t.db");
        let mut conn = db::open_at(&db_path).unwrap();
        let r1 = backfill_files(&mut conn, &[p.clone()], None).unwrap();
        assert_eq!(r1.files_scanned, 1);
        assert_eq!(r1.events_inserted, 2); // Stop + PostToolUse

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 2);

        // Second run on the same (unchanged) file should be a no-op.
        let r2 = backfill_files(&mut conn, &[p.clone()], None).unwrap();
        assert_eq!(r2.events_inserted, 0);
    }

    #[test]
    fn mtime_change_triggers_rescan_with_dedup() {
        let tmp = tempfile::tempdir().unwrap();
        let proj_root = tmp.path().join("projects");
        let p = fixture_jsonl(&proj_root, "s1", &[
            r#"{"type":"assistant","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"content":[]}}"#,
        ]);
        let db_path = tmp.path().join("t.db");
        let mut conn = db::open_at(&db_path).unwrap();
        backfill_files(&mut conn, &[p.clone()], None).unwrap();

        // Append a new line, bump mtime by rewriting the file.
        std::fs::write(
            &p,
            "\
{\"type\":\"assistant\",\"sessionId\":\"s1\",\"timestamp\":\"2026-05-15T10:00:00Z\",\"message\":{\"content\":[]}}
{\"type\":\"assistant\",\"sessionId\":\"s1\",\"timestamp\":\"2026-05-15T10:00:30Z\",\"message\":{\"content\":[]}}
",
        )
        .unwrap();
        // Touch mtime forward (some filesystems may have second-granularity).
        let later = std::time::SystemTime::now() + std::time::Duration::from_secs(2);
        filetime::set_file_mtime(&p, filetime::FileTime::from_system_time(later)).ok();

        let r = backfill_files(&mut conn, &[p.clone()], None).unwrap();
        // Only the new event is added; the duplicate is ignored via dedup_key.
        assert!(r.events_inserted >= 1);
        let total: i64 = conn
            .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total, 2);
    }
}
```

- [ ] **Step 2: Add `filetime` test dependency**

Edit `crates/observer-ingest/Cargo.toml` `[dev-dependencies]`:

```toml
filetime = "0.2"
```

- [ ] **Step 3: Verify**

Run: `cargo test -p observer-ingest --lib`
Expected: 7 tests pass (4 from jsonl + 3 from scanner).

- [ ] **Step 4: Commit**

```bash
git add crates/observer-ingest/src/scanner.rs crates/observer-ingest/Cargo.toml
git commit -m "feat(ingest): directory scanner with mtime-based incremental backfill"
```

---

## Task 9: observer-ingest — materialization

**Files:**
- Modify: `crates/observer-ingest/src/materialize.rs`

- [ ] **Step 1: Write materializer**

```rust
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
        .query_row(
            "SELECT COALESCE(MAX(id), 0) FROM raw_events",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if max_id <= last_id {
        return Ok(report);
    }

    // Fetch new raw events in id order.
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "SELECT id, ts, event_type, session_id, source, payload
             FROM raw_events
             WHERE id > ?1
             ORDER BY id ASC",
        )?;
        let rows = stmt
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
            .collect::<Result<Vec<_>, _>>()?;

        for (event_id, ts, event_type_str, session_id, _source, payload_str) in &rows {
            report.events_processed += 1;
            let Some(sid) = session_id else { continue; };
            let Ok(event_type) = event_type_str.parse::<EventType>() else { continue; };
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
                    let inserted = insert_compaction(&tx, sid, ts, *event_id, &payload, event_type)?;
                    if inserted {
                        report.compactions_inserted += 1;
                    }
                }
                _ => { /* PreToolUse / FileChanged / Notification — ignored for Phase 1 */ }
            }
        }

        if let Some((max, _)) = rows.iter().map(|r| (r.0, ())).max_by_key(|x| x.0) {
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
    let Some(p) = payload.get("cwd").and_then(|v| v.as_str()) else { return Ok(()); };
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
    let Some(usage) = usage else { return Ok(false); };
    let model = payload
        .get("message")
        .and_then(|m| m.get("model"))
        .and_then(|v| v.as_str())
        .or_else(|| payload.get("model").and_then(|v| v.as_str()))
        .unwrap_or("unknown")
        .to_string();
    let input = usage.get("input_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let output = usage.get("output_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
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
            session_id, next_seq, ts, model,
            input as i64, output as i64, cache_read as i64, cache_write as i64, cost
        ],
    )?;

    // Accumulate into sessions row.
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
            model, input as i64, output as i64, cache_read as i64, cache_write as i64,
            cost, Utc::now().to_rfc3339(), session_id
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
    let input_summary = payload
        .get("input")
        .map(|v| {
            let s = v.to_string();
            if s.len() > 200 {
                format!("{}…", &s[..200])
            } else {
                s
            }
        });
    let duration_ms = payload
        .get("duration_ms")
        .and_then(|v| v.as_i64());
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
            (session_id, seq, tool_name, started_at, duration_ms, input_summary, success, raw_event_id)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            session_id, next_seq, tool_name, ts,
            duration_ms, input_summary, success, raw_event_id
        ],
    )?;

    if n > 0 {
        tx.execute(
            "UPDATE sessions SET tool_call_count = tool_call_count + 1,
                                  materialized_at = ?1
             WHERE session_id = ?2",
            params![Utc::now().to_rfc3339(), session_id],
        )?;
    }
    Ok(n > 0)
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
        EventType::PreCompact => (
            payload.get("tokens").and_then(|v| v.as_i64()),
            None,
        ),
        EventType::PostCompact => (
            payload.get("tokens_before").and_then(|v| v.as_i64()),
            payload.get("tokens_after").and_then(|v| v.as_i64()),
        ),
        _ => (None, None),
    };

    // For Phase 1, both Pre and Post insert one compactions row;
    // duplicate Pre→Post pairs are tolerated. Production materializer can
    // be smarter (Phase 2).
    let n = tx.execute(
        "INSERT INTO compactions (session_id, ts, tokens_before, tokens_after, raw_event_id)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![session_id, ts, before, after, raw_event_id],
    )?;
    if n > 0 && event_type == EventType::PostCompact {
        tx.execute(
            "UPDATE sessions SET compact_count = compact_count + 1 WHERE session_id = ?1",
            params![session_id],
        )?;
    }
    Ok(n > 0)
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

    fn insert_raw(conn: &Connection, event_type: &str, session_id: &str, ts: &str, payload: serde_json::Value) {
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

        insert_raw(&conn, "SessionStart", "s1", "2026-05-15T10:00:00Z",
            serde_json::json!({"cwd": "/Users/me/code/proj-a"}));

        let report = materialize_all(&mut conn).unwrap();
        assert_eq!(report.events_processed, 1);
        assert_eq!(report.sessions_touched, 1);

        let pp: String = conn.query_row(
            "SELECT project_path FROM sessions WHERE session_id='s1'", [], |r| r.get(0)
        ).unwrap();
        assert_eq!(pp, "/Users/me/code/proj-a");

        let pcount: i64 = conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0)).unwrap();
        assert_eq!(pcount, 1);
    }

    #[test]
    fn materialize_stop_accumulates_tokens_and_cost() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        insert_raw(&conn, "SessionStart", "s1", "2026-05-15T10:00:00Z",
            serde_json::json!({"cwd": "/p"}));
        insert_raw(&conn, "Stop", "s1", "2026-05-15T10:01:00Z", serde_json::json!({
            "message": {"model": "claude-opus-4-7",
                        "usage": {"input_tokens": 1_000_000, "output_tokens": 0}}
        }));

        let _ = materialize_all(&mut conn).unwrap();
        let (input, cost): (i64, f64) = conn.query_row(
            "SELECT input_tokens, cost_usd FROM sessions WHERE session_id='s1'", [], |r| Ok((r.get(0)?, r.get(1)?))
        ).unwrap();
        assert_eq!(input, 1_000_000);
        assert!((cost - 15.0).abs() < 1e-6);
    }

    #[test]
    fn materialize_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let mut conn = db::open_at(&tmp.path().join("t.db")).unwrap();
        pricing::sync_into_db(&conn, &pricing::embedded().unwrap()).unwrap();

        insert_raw(&conn, "PostToolUse", "s1", "2026-05-15T10:00:00Z",
            serde_json::json!({"name":"Read","id":"tu1"}));
        materialize_all(&mut conn).unwrap();
        let r2 = materialize_all(&mut conn).unwrap();
        assert_eq!(r2.events_processed, 0);

        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM tool_calls WHERE session_id='s1'", [], |r| r.get(0)
        ).unwrap();
        assert_eq!(count, 1);
    }
}
```

- [ ] **Step 2: Verify**

Run: `cargo test -p observer-ingest --lib`
Expected: 10 tests pass (4 jsonl + 3 scanner + 3 materialize).

- [ ] **Step 3: Commit**

```bash
git add crates/observer-ingest/src/materialize.rs
git commit -m "feat(ingest): materialize raw_events into sessions/tool_calls/messages/compactions"
```

---

## Task 10: observer-debug CLI

**Files:**
- Modify: `crates/observer-ingest/src/bin/observer-debug.rs`

- [ ] **Step 1: Write CLI**

```rust
//! observer-debug: developer CLI to verify Observer's SQLite state.

use anyhow::Result;
use clap::{Parser, Subcommand};
use observer_core::{db, paths, pricing};
use rusqlite::Connection;

#[derive(Parser)]
#[command(name = "observer-debug", version, about = "Inspect VibeObserver data")]
struct Cli {
    /// Path to observer.db (defaults to ~/Library/Application Support/VibeObserver/observer.db)
    #[arg(long)]
    db: Option<std::path::PathBuf>,

    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show a summary of the database.
    Summary,
    /// List the most recent N sessions.
    Sessions {
        #[arg(short, long, default_value_t = 20)]
        limit: u32,
    },
    /// Backfill ~/.claude/projects/ now.
    Backfill,
    /// Run materialization now.
    Materialize,
    /// Show the latest N transparency log entries.
    Audit {
        #[arg(short, long, default_value_t = 30)]
        limit: u32,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let path = cli.db.clone().map(Ok).unwrap_or_else(paths::db_path)?;
    let mut conn = db::open_at(&path)?;
    pricing::sync_into_db(&conn, &pricing::embedded()?)?;

    match cli.cmd {
        Cmd::Summary => summary(&conn)?,
        Cmd::Sessions { limit } => list_sessions(&conn, limit)?,
        Cmd::Backfill => {
            let r = observer_ingest::scanner::backfill_all(&mut conn, Some(&|done, total, evts| {
                eprintln!("backfill: {done}/{total} files, {evts} events");
            }))?;
            println!(
                "backfill complete: files={}, events={}, line_failures={}",
                r.files_scanned, r.events_inserted, r.lines_failed
            );
        }
        Cmd::Materialize => {
            let r = observer_ingest::materialize::materialize_all(&mut conn)?;
            println!(
                "materialize: events={}, sessions={}, tool_calls={}, messages={}, compactions={}",
                r.events_processed,
                r.sessions_touched,
                r.tool_calls_inserted,
                r.messages_inserted,
                r.compactions_inserted
            );
        }
        Cmd::Audit { limit } => audit(&conn, limit)?,
    }
    Ok(())
}

fn summary(conn: &Connection) -> Result<()> {
    let raw: i64 = conn.query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))?;
    let sessions: i64 = conn.query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))?;
    let projects: i64 = conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;
    let total_cost: f64 = conn
        .query_row("SELECT COALESCE(SUM(cost_usd),0) FROM sessions", [], |r| r.get(0))
        .unwrap_or(0.0);
    println!("raw_events: {raw}");
    println!("sessions:   {sessions}");
    println!("projects:   {projects}");
    println!("total cost: ${total_cost:.2}");
    Ok(())
}

fn list_sessions(conn: &Connection, limit: u32) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT session_id, project_path, started_at, model, cost_usd, tool_call_count
         FROM sessions ORDER BY started_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Option<String>>(3)?,
            r.get::<_, f64>(4)?,
            r.get::<_, i64>(5)?,
        ))
    })?;
    println!("{:<24} {:<32} {:<20} {:<22} {:>8} {:>6}",
             "session_id", "project", "started_at", "model", "cost", "tools");
    for row in rows {
        let (sid, proj, started, model, cost, tools) = row?;
        println!("{:<24} {:<32} {:<20} {:<22} {:>8.4} {:>6}",
                 sid,
                 proj.unwrap_or_else(|| "-".into()),
                 &started[..started.len().min(19)],
                 model.unwrap_or_else(|| "-".into()),
                 cost,
                 tools);
    }
    Ok(())
}

fn audit(conn: &Connection, limit: u32) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT ts, actor, action, ok, error_msg FROM transparency_log
         ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map([limit], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, i64>(3)?,
            r.get::<_, Option<String>>(4)?,
        ))
    })?;
    for row in rows {
        let (ts, actor, action, ok, err) = row?;
        let mark = if ok == 1 { "OK " } else { "ERR" };
        match err {
            Some(e) => println!("{ts}  {mark}  {actor:<12} {action:<30} {e}"),
            None => println!("{ts}  {mark}  {actor:<12} {action}"),
        }
    }
    Ok(())
}
```

- [ ] **Step 2: Build & smoke-test**

Run: `cargo build -p observer-ingest --bin observer-debug`
Expected: clean build.

Run: `./target/debug/observer-debug --db /tmp/_smoke.db summary`
Expected: prints zero counts (DB is created on demand).

- [ ] **Step 3: Commit**

```bash
git add crates/observer-ingest/src/bin/observer-debug.rs
git commit -m "feat(ingest): observer-debug CLI for summary/sessions/backfill/audit"
```

---

## Task 11: End-to-end smoke test with golden fixture

**Files:**
- Create: `crates/observer-ingest/tests/fixtures/proj-golden/session-aaa.jsonl`
- Create: `crates/observer-ingest/tests/golden.rs`

- [ ] **Step 1: Create the fixture file**

Create `crates/observer-ingest/tests/fixtures/proj-golden/session-aaa.jsonl`:

```jsonl
{"type":"session_start","sessionId":"aaa","timestamp":"2026-05-15T10:00:00Z","cwd":"/Users/me/code/golden"}
{"type":"user","sessionId":"aaa","timestamp":"2026-05-15T10:00:05Z","text":"hello"}
{"type":"assistant","sessionId":"aaa","timestamp":"2026-05-15T10:00:06Z","message":{"model":"claude-sonnet-4-6","usage":{"input_tokens":100,"output_tokens":50,"cache_read_input_tokens":200},"content":[{"type":"tool_use","id":"tu_1","name":"Read","input":{"path":"/x"}}]}}
{"type":"assistant","sessionId":"aaa","timestamp":"2026-05-15T10:00:09Z","message":{"model":"claude-sonnet-4-6","usage":{"input_tokens":300,"output_tokens":150,"cache_read_input_tokens":600},"content":[{"type":"tool_use","id":"tu_2","name":"Bash","input":{"cmd":"ls"}},{"type":"tool_use","id":"tu_3","name":"Read","input":{"path":"/x"}}]}}
{"type":"summary","sessionId":"aaa","timestamp":"2026-05-15T10:01:00Z","tokens_before":40000,"tokens_after":8000}
```

- [ ] **Step 2: Write the test**

Create `crates/observer-ingest/tests/golden.rs`:

```rust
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
    // The golden file has: 1 session_start + 2 assistant (1 tool each + 1 with 2 tools) + 1 summary
    // = 1 SessionStart + 2 Stop + 3 PostToolUse + 1 PostCompact = 7 events
    assert_eq!(backfill.events_inserted, 7);

    let mat = materialize::materialize_all(&mut conn).unwrap();
    assert_eq!(mat.events_processed, 7);
    assert_eq!(mat.sessions_touched, 1);
    assert_eq!(mat.tool_calls_inserted, 3);
    assert_eq!(mat.messages_inserted, 2);
    assert!(mat.compactions_inserted >= 1);

    // Verify final state.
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

    // Project row exists.
    let path: String = conn.query_row(
        "SELECT path FROM projects LIMIT 1", [], |r| r.get(0)
    ).unwrap();
    assert_eq!(path, "/Users/me/code/golden");
}
```

- [ ] **Step 3: Run all tests**

Run: `cargo test --workspace`
Expected: all tests pass (core + hook + ingest + golden).

- [ ] **Step 4: Commit**

```bash
git add crates/observer-ingest/tests/
git commit -m "test(ingest): golden fixture end-to-end smoke test"
```

---

## Task 12: Workspace-wide lint & formatting gate

**Files:**
- Create: `.cargo/config.toml`

- [ ] **Step 1: Add cargo config to keep warnings strict**

Create `.cargo/config.toml`:

```toml
[alias]
ci-test = "test --workspace --all-features"
ci-lint = "clippy --workspace --all-targets -- -D warnings"
ci-fmt = "fmt --all -- --check"
```

- [ ] **Step 2: Run the gates**

Run: `cargo ci-fmt`
Expected: clean (or run `cargo fmt --all` then re-run).

Run: `cargo ci-lint`
Expected: 0 warnings, 0 errors.

Run: `cargo ci-test`
Expected: all tests green.

- [ ] **Step 3: Commit**

```bash
git add .cargo/
git commit -m "chore: cargo aliases for ci-test/ci-lint/ci-fmt"
```

---

# Plan 1 Verification Checklist

When all 12 tasks are committed:

- `cargo ci-test` passes (≥ 20 tests across 3 crates + golden e2e)
- `cargo ci-lint` passes with `-D warnings`
- `observer-debug summary` prints expected zeros on a fresh DB
- `observer-debug backfill` succeeds against a real `~/.claude/projects/` (manual smoke)
- The `observer-hook` binary, when invoked with a stub stdin JSON, writes a row to `~/Library/Application Support/VibeObserver/observer.db` and exits 0 — verifiable manually:

```bash
echo '{"session_id":"manual","timestamp":"2026-05-16T08:00:00Z"}' \
  | ./target/debug/observer-hook PostToolUse
./target/debug/observer-debug summary
# raw_events: 1
```

After this plan, the next plan ("Plan 2: Tauri app + onboarding + transparency panel") adds: the Tauri shell, settings.json install/uninstall, dry-run validation, FSEvents watcher with polling fallback, query commands for the future UI, and the welcome/settings/transparency pages.
