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
            let r = observer_ingest::scanner::backfill_all(
                &mut conn,
                Some(&|done, total, evts| {
                    eprintln!("backfill: {done}/{total} files, {evts} events");
                }),
            )?;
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
        .query_row("SELECT COALESCE(SUM(cost_usd),0) FROM sessions", [], |r| {
            r.get(0)
        })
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
    println!(
        "{:<24} {:<32} {:<20} {:<22} {:>8} {:>6}",
        "session_id", "project", "started_at", "model", "cost", "tools"
    );
    for row in rows {
        let (sid, proj, started, model, cost, tools) = row?;
        println!(
            "{:<24} {:<32} {:<20} {:<22} {:>8.4} {:>6}",
            sid,
            proj.unwrap_or_else(|| "-".into()),
            &started[..started.len().min(19)],
            model.unwrap_or_else(|| "-".into()),
            cost,
            tools
        );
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
