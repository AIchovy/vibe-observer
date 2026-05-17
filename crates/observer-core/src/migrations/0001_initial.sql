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
