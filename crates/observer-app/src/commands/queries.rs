use anyhow::Result;
use observer_core::db;
use rusqlite::params;
use serde::Serialize;

#[derive(Serialize, Default)]
pub struct Summary {
    pub today_cost_usd: f64,
    pub month_cost_usd: f64,
    pub total_cost_usd: f64,
    pub total_sessions: i64,
    pub total_projects: i64,
    pub today_tokens: i64,
    pub month_tokens: i64,
}

#[derive(Serialize)]
pub struct SessionRow {
    pub session_id: String,
    pub project_path: Option<String>,
    pub started_at: String,
    pub model: Option<String>,
    pub cost_usd: f64,
    pub tool_call_count: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
}

#[derive(Serialize)]
pub struct AuditRow {
    pub ts: String,
    pub actor: String,
    pub action: String,
    pub ok: bool,
    pub error_msg: Option<String>,
    pub detail: Option<String>,
}

pub fn summary_impl() -> Result<Summary> {
    let conn = db::open_default()?;
    let total_cost_usd: f64 = conn
        .query_row("SELECT COALESCE(SUM(cost_usd),0) FROM sessions", [], |r| {
            r.get(0)
        })
        .unwrap_or(0.0);
    // Time-bucketed totals MUST aggregate at the message level, not the
    // session level. A long session that starts before midnight and keeps
    // running keeps accumulating messages today; using session.started_at
    // as the time filter would hide all today-spend that happens inside a
    // yesterday-started session. (Real bug: a 3d2c02a2-... session that
    // began 5/15 carried $461 of spend on 5/16 — under the old logic
    // 'Today' showed $7 instead of $469.)
    let today_cost_usd: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost_usd),0) FROM messages
             WHERE date(ts, 'localtime') = date('now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let month_cost_usd: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost_usd),0) FROM messages
             WHERE strftime('%Y-%m', ts, 'localtime') = strftime('%Y-%m', 'now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let total_sessions: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .unwrap_or(0);
    let total_projects: i64 = conn
        .query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))
        .unwrap_or(0);
    let today_tokens: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(input_tokens+output_tokens+cache_read_tokens),0) FROM messages
             WHERE date(ts, 'localtime') = date('now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let month_tokens: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(input_tokens+output_tokens+cache_read_tokens),0) FROM messages
             WHERE strftime('%Y-%m', ts, 'localtime') = strftime('%Y-%m', 'now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(Summary {
        today_cost_usd,
        month_cost_usd,
        total_cost_usd,
        total_sessions,
        total_projects,
        today_tokens,
        month_tokens,
    })
}

pub fn list_recent_sessions_impl(limit: i64) -> Result<Vec<SessionRow>> {
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT session_id, project_path, started_at, model, cost_usd, tool_call_count,
                input_tokens, output_tokens, cache_read_tokens
         FROM sessions ORDER BY started_at DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |r| {
        Ok(SessionRow {
            session_id: r.get(0)?,
            project_path: r.get(1)?,
            started_at: r.get(2)?,
            model: r.get(3)?,
            cost_usd: r.get(4)?,
            tool_call_count: r.get(5)?,
            input_tokens: r.get(6)?,
            output_tokens: r.get(7)?,
            cache_read_tokens: r.get(8)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

// --- Dashboard 4-section queries ---

#[derive(Serialize)]
pub struct BreakdownRow {
    pub key: String,
    pub cost_usd: f64,
    pub tokens: i64,
    pub count: i64,
    /// For "by project" rows: how many distinct sub-paths (worktrees)
    /// roll up into this project root. Omitted for non-project breakdowns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children_count: Option<i64>,
}

/// SQL fragment that derives a "project root" from `project_path`,
/// collapsing Claude Code worktrees (`<root>/.claude/worktrees/<name>`)
/// back to their parent project.
const PROJECT_ROOT_EXPR: &str = "
    CASE
        WHEN instr(project_path, '/.claude/worktrees/') > 0
            THEN substr(project_path, 1, instr(project_path, '/.claude/worktrees/') - 1)
        ELSE COALESCE(project_path, '(unknown)')
    END";

#[derive(Serialize)]
pub struct DailyPoint {
    pub day: String,
    pub cost_usd: f64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cache_read_tokens: i64,
    pub cache_write_tokens: i64,
}

#[derive(Serialize)]
pub struct CacheStats {
    pub overall_hit_rate: f64,
    pub total_input_tokens: i64,
    pub total_cache_read_tokens: i64,
    pub total_output_tokens: i64,
    pub total_cache_write_tokens: i64,
}

#[derive(Serialize)]
pub struct HeatmapCell {
    pub day_of_week: i64,
    pub hour: i64,
    pub count: i64,
}

#[derive(Serialize)]
pub struct FileAccessRow {
    pub path: String,
    pub access_count: i64,
    pub sessions_seen: i64,
}

#[derive(Serialize)]
pub struct LoopWarning {
    pub kind: String, // "repeated_read" | "failing_command"
    pub session_id: String,
    pub detail: String,
    pub count: i64,
}

#[derive(Serialize)]
pub struct ToolCallDetail {
    pub seq: i64,
    pub tool_name: String,
    pub started_at: String,
    pub duration_ms: Option<i64>,
    pub success: Option<i64>,
    pub input_summary: Option<String>,
}

#[derive(Serialize)]
pub struct SessionDetail {
    pub session: SessionRow,
    pub tool_calls: Vec<ToolCallDetail>,
}

/// A single item on the Session detail conversation timeline.
/// Built from raw_events so it can show the actual chat flow:
/// user prompts, assistant text, tool_use blocks, tool_results,
/// and compaction markers — in chronological order.
#[derive(Serialize)]
pub struct TimelineItem {
    pub idx: i64,
    pub ts: String,
    /// One of: "user_prompt" | "assistant_text" | "tool_use"
    ///         | "tool_result" | "compact" | "session_start"
    pub kind: String,
    /// Plain text content (user prompt / assistant text / tool_result content).
    /// Truncated server-side at ~2000 chars to keep payloads small.
    pub text: Option<String>,
    pub truncated: bool,
    /// For tool_use / tool_result.
    pub tool_name: Option<String>,
    pub tool_use_id: Option<String>,
    /// Stringified JSON of the tool input (truncated). Only for tool_use.
    pub tool_input: Option<String>,
    /// For tool_use: looked up from tool_calls.success.
    pub success: Option<i64>,
    pub duration_ms: Option<i64>,
    /// For tool_result.
    pub is_error: Option<bool>,
    /// For assistant messages.
    pub model: Option<String>,
    pub cost_usd: Option<f64>,
}

const TIMELINE_TEXT_LIMIT: usize = 2000;

fn truncate_text(s: &str) -> (String, bool) {
    if s.len() <= TIMELINE_TEXT_LIMIT {
        return (s.to_string(), false);
    }
    let mut cut = TIMELINE_TEXT_LIMIT;
    while cut > 0 && !s.is_char_boundary(cut) {
        cut -= 1;
    }
    (format!("{}…", &s[..cut]), true)
}

#[derive(Serialize)]
pub struct SessionSpan {
    pub idx: i64,
    /// One of: "user" | "assistant" | "tool" | "compact" | "session_start"
    pub kind: String,
    pub label: String,
    /// Seconds from session start (float). May be 0 for the very first item.
    pub start_sec: f64,
    /// Span length in seconds. 0 for instantaneous events (user prompt, etc.).
    pub duration_sec: f64,
    /// Absolute RFC3339 start timestamp — useful for tooltips.
    pub start_ts: String,
    /// Some(true) = ok, Some(false) = error, None = unknown.
    pub success: Option<bool>,
    /// Index back into the conversation timeline (TimelineItem.idx) so the
    /// UI can scroll-link the Gantt bar to the chat row.
    pub timeline_idx: Option<i64>,
}

#[derive(Serialize)]
pub struct EfficiencyRow {
    pub session_id: String,
    pub project_path: Option<String>,
    pub started_at: String,
    pub cost_usd: f64,
    pub tool_call_count: i64,
    /// 1 = 100%, 0 = 0%, null = no success data yet.
    pub success_rate: Option<f64>,
    pub failures: i64,
    pub compact_count: i64,
    /// cost / tool_call_count — higher means more expense per action.
    pub cost_per_tool: f64,
}

/// Sessions that may be inefficient: high cost relative to tool calls,
/// or low tool-call success rate, or many context compactions. Surfaces
/// the top-N candidates (by cost_per_tool) so the user can drill in.
pub fn efficiency_sessions_impl(
    days: i64,
    min_cost: f64,
    limit: i64,
) -> Result<Vec<EfficiencyRow>> {
    let conn = db::open_default()?;
    // Aggregate per-session success counts in one go to avoid n+1.
    let mut stmt = conn.prepare(
        "SELECT s.session_id, s.project_path, s.started_at, s.cost_usd,
                s.tool_call_count, s.compact_count,
                COALESCE((SELECT COUNT(*) FROM tool_calls t
                          WHERE t.session_id = s.session_id AND t.success = 1), 0) AS ok,
                COALESCE((SELECT COUNT(*) FROM tool_calls t
                          WHERE t.session_id = s.session_id AND t.success = 0), 0) AS fail,
                COALESCE((SELECT COUNT(*) FROM tool_calls t
                          WHERE t.session_id = s.session_id AND t.success IS NOT NULL), 0) AS known
         FROM sessions s
         WHERE s.started_at >= datetime('now', ?1)
           AND s.cost_usd >= ?2
           AND s.tool_call_count > 0
         ORDER BY s.cost_usd / NULLIF(s.tool_call_count, 0) DESC
         LIMIT ?3",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg, min_cost, limit], |r| {
        let session_id: String = r.get(0)?;
        let project_path: Option<String> = r.get(1)?;
        let started_at: String = r.get(2)?;
        let cost_usd: f64 = r.get(3)?;
        let tool_call_count: i64 = r.get(4)?;
        let compact_count: i64 = r.get(5)?;
        let ok: i64 = r.get(6)?;
        let fail: i64 = r.get(7)?;
        let known: i64 = r.get(8)?;
        let success_rate = if known > 0 {
            Some(ok as f64 / known as f64)
        } else {
            None
        };
        let cost_per_tool = if tool_call_count > 0 {
            cost_usd / tool_call_count as f64
        } else {
            0.0
        };
        Ok(EfficiencyRow {
            session_id,
            project_path,
            started_at,
            cost_usd,
            tool_call_count,
            success_rate,
            failures: fail,
            compact_count,
            cost_per_tool,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Tracing-style spans for the session. Each tool_use is paired with its
/// matching ToolResult (by tool_use_id) so we get a real wall-clock
/// duration; each assistant Stop turn gets a "thinking + generating"
/// span from the previous incoming event to itself.
pub fn session_spans_impl(session_id: &str) -> Result<Vec<SessionSpan>> {
    use chrono::DateTime;
    let conn = db::open_default()?;

    // Pull every event in chronological order.
    let mut stmt = conn.prepare(
        "SELECT ts, event_type, payload
         FROM raw_events
         WHERE session_id = ?1
         ORDER BY ts ASC, id ASC",
    )?;
    let rows: Vec<(String, String, String)> = stmt
        .query_map(params![session_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    if rows.is_empty() {
        return Ok(vec![]);
    }

    // Anchor: earliest event ts in the session.
    let parse = |s: &str| -> Option<DateTime<chrono::Utc>> {
        DateTime::parse_from_rfc3339(s)
            .ok()
            .map(|t| t.with_timezone(&chrono::Utc))
    };
    let t0 = parse(&rows[0].0).ok_or_else(|| anyhow::anyhow!("can't parse first ts"))?;

    // First pass: collect ToolResult ts by tool_use_id so we can close
    // tool spans.
    let mut result_ts: std::collections::HashMap<String, (String, Option<bool>)> =
        std::collections::HashMap::new();
    for (ts, kind, payload_str) in &rows {
        if kind != "ToolResult" {
            continue;
        }
        let payload: serde_json::Value =
            serde_json::from_str(payload_str).unwrap_or(serde_json::Value::Null);
        let Some(id) = payload.get("tool_use_id").and_then(|v| v.as_str()) else {
            continue;
        };
        let is_error = payload.get("is_error").and_then(|v| v.as_bool());
        // First matching result wins (chronological iteration).
        result_ts
            .entry(id.to_string())
            .or_insert_with(|| (ts.clone(), is_error));
    }

    // Second pass: emit spans. Track an "incoming-edge" timestamp that
    // marks when the latest user input / tool_result / compact finished,
    // so an assistant Stop can use it as its span start.
    let mut spans: Vec<SessionSpan> = Vec::new();
    let mut idx: i64 = 0;
    let mut timeline_idx: i64 = 0;
    let mut last_incoming: chrono::DateTime<chrono::Utc> = t0;

    let to_sec =
        |t: chrono::DateTime<chrono::Utc>| -> f64 { (t - t0).num_milliseconds() as f64 / 1000.0 };

    for (ts, kind, payload_str) in &rows {
        let Some(this_ts) = parse(ts) else {
            continue;
        };
        let payload: serde_json::Value =
            serde_json::from_str(payload_str).unwrap_or(serde_json::Value::Null);

        match kind.as_str() {
            "SessionStart" => {
                spans.push(SessionSpan {
                    idx,
                    kind: "session_start".into(),
                    label: "session start".into(),
                    start_sec: to_sec(this_ts),
                    duration_sec: 0.0,
                    start_ts: ts.clone(),
                    success: None,
                    timeline_idx: Some(timeline_idx),
                });
                idx += 1;
                timeline_idx += 1;
                last_incoming = this_ts;
            }
            "UserPrompt" => {
                let raw = payload.get("text").and_then(|v| v.as_str()).unwrap_or("");
                let label = trim_label(raw, 60);
                spans.push(SessionSpan {
                    idx,
                    kind: "user".into(),
                    label: if label.is_empty() {
                        "user prompt".into()
                    } else {
                        label
                    },
                    start_sec: to_sec(this_ts),
                    duration_sec: 0.0,
                    start_ts: ts.clone(),
                    success: None,
                    timeline_idx: Some(timeline_idx),
                });
                idx += 1;
                timeline_idx += 1;
                last_incoming = this_ts;
            }
            "Stop" => {
                let model = payload
                    .get("message")
                    .and_then(|m| m.get("model"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("assistant");
                // Look inside the content array for visible text length so
                // the label hints at substance vs. tool-only turns.
                let content = payload.get("message").and_then(|m| m.get("content"));
                let mut tool_blocks: Vec<&serde_json::Value> = Vec::new();
                let mut text_chars: usize = 0;
                if let Some(arr) = content.and_then(|v| v.as_array()) {
                    for block in arr {
                        match block.get("type").and_then(|v| v.as_str()) {
                            Some("text") => {
                                text_chars += block
                                    .get("text")
                                    .and_then(|v| v.as_str())
                                    .map(|s| s.chars().count())
                                    .unwrap_or(0);
                            }
                            Some("tool_use") => tool_blocks.push(block),
                            _ => {}
                        }
                    }
                }

                // If there's visible assistant text, emit an "assistant"
                // thinking-span (from last_incoming to this_ts).
                if text_chars > 0 {
                    let start = last_incoming.max(t0);
                    let duration = (this_ts - start).num_milliseconds() as f64 / 1000.0;
                    spans.push(SessionSpan {
                        idx,
                        kind: "assistant".into(),
                        label: format!("{model} · {text_chars} chars"),
                        start_sec: to_sec(start),
                        duration_sec: duration.max(0.0),
                        start_ts: ts.clone(),
                        success: None,
                        timeline_idx: Some(timeline_idx),
                    });
                    idx += 1;
                    timeline_idx += 1;
                }

                // For each tool_use, the span runs from this Stop's ts
                // (when the tool_use was issued) until the matching
                // ToolResult, if any.
                for block in tool_blocks {
                    let tool_name = block
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("tool")
                        .to_string();
                    let tool_use_id = block.get("id").and_then(|v| v.as_str()).map(str::to_string);
                    let (end_ts, is_error) = tool_use_id
                        .as_deref()
                        .and_then(|id| result_ts.get(id))
                        .cloned()
                        .map(|(ts, e)| (parse(&ts), e))
                        .unwrap_or((None, None));
                    let end = end_ts.unwrap_or(this_ts);
                    let duration = (end - this_ts).num_milliseconds() as f64 / 1000.0;
                    spans.push(SessionSpan {
                        idx,
                        kind: "tool".into(),
                        label: tool_name,
                        start_sec: to_sec(this_ts),
                        duration_sec: duration.max(0.0),
                        start_ts: ts.clone(),
                        success: is_error.map(|e| !e),
                        timeline_idx: Some(timeline_idx),
                    });
                    idx += 1;
                    timeline_idx += 1;
                }

                last_incoming = this_ts;
            }
            "ToolResult" => {
                // Walk timeline_idx forward so the UI cross-reference
                // stays aligned with TimelineItem indices, but don't
                // emit a separate Gantt bar for results (they're folded
                // into the matching tool span).
                timeline_idx += 1;
                last_incoming = this_ts;
            }
            "PreCompact" | "PostCompact" => {
                spans.push(SessionSpan {
                    idx,
                    kind: "compact".into(),
                    label: "context compaction".into(),
                    start_sec: to_sec(this_ts),
                    duration_sec: 0.0,
                    start_ts: ts.clone(),
                    success: None,
                    timeline_idx: Some(timeline_idx),
                });
                idx += 1;
                timeline_idx += 1;
                last_incoming = this_ts;
            }
            _ => {}
        }
    }

    Ok(spans)
}

fn trim_label(s: &str, max: usize) -> String {
    let one_line: String = s.lines().next().unwrap_or("").chars().take(max).collect();
    if s.chars().count() > one_line.chars().count() {
        format!("{}…", one_line.trim_end())
    } else {
        one_line.trim_end().to_string()
    }
}

pub fn session_timeline_impl(session_id: &str) -> Result<Vec<TimelineItem>> {
    let conn = db::open_default()?;
    // Pull every raw_event for the session in chronological order. We'll
    // expand assistant messages into per-block items (text + each tool_use)
    // ourselves so they show up as distinct rows.
    let mut stmt = conn.prepare(
        "SELECT id, ts, event_type, payload
         FROM raw_events
         WHERE session_id = ?1
         ORDER BY ts ASC, id ASC",
    )?;
    let rows: Vec<(i64, String, String, String)> = stmt
        .query_map(params![session_id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    // Pre-fetch success + duration for all tool_calls in this session so we
    // can decorate tool_use items.
    let mut tool_meta: std::collections::HashMap<String, (Option<i64>, Option<i64>)> =
        std::collections::HashMap::new();
    {
        let mut tstmt = conn.prepare(
            "SELECT tool_use_id, success, duration_ms FROM tool_calls
             WHERE session_id = ?1 AND tool_use_id IS NOT NULL",
        )?;
        for row in tstmt
            .query_map(params![session_id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                ))
            })?
            .filter_map(|r| r.ok())
        {
            tool_meta.insert(row.0, (row.1, row.2));
        }
    }

    let mut out: Vec<TimelineItem> = Vec::new();
    let mut idx: i64 = 0;
    for (_id, ts, event_type, payload_str) in &rows {
        let payload: serde_json::Value =
            serde_json::from_str(payload_str).unwrap_or(serde_json::Value::Null);
        match event_type.as_str() {
            "SessionStart" => {
                out.push(TimelineItem {
                    idx,
                    ts: ts.clone(),
                    kind: "session_start".into(),
                    text: payload
                        .get("cwd")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string()),
                    truncated: false,
                    tool_name: None,
                    tool_use_id: None,
                    tool_input: None,
                    success: None,
                    duration_ms: None,
                    is_error: None,
                    model: None,
                    cost_usd: None,
                });
                idx += 1;
            }
            "UserPrompt" => {
                let raw = payload
                    .get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let (text, truncated) = truncate_text(&raw);
                out.push(TimelineItem {
                    idx,
                    ts: ts.clone(),
                    kind: "user_prompt".into(),
                    text: Some(text),
                    truncated,
                    tool_name: None,
                    tool_use_id: None,
                    tool_input: None,
                    success: None,
                    duration_ms: None,
                    is_error: None,
                    model: None,
                    cost_usd: None,
                });
                idx += 1;
            }
            "Stop" => {
                // The Stop event carries the full assistant JSONL line.
                // Split it into (a) assistant text block(s) and (b) one
                // tool_use entry per tool_use block.
                let model = payload
                    .get("message")
                    .and_then(|m| m.get("model"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let content = payload.get("message").and_then(|m| m.get("content"));
                let mut text_segments: Vec<String> = Vec::new();
                let mut tool_blocks: Vec<&serde_json::Value> = Vec::new();
                if let Some(arr) = content.and_then(|v| v.as_array()) {
                    for block in arr {
                        match block.get("type").and_then(|v| v.as_str()) {
                            Some("text") => {
                                if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                                    text_segments.push(t.to_string());
                                }
                            }
                            Some("tool_use") => tool_blocks.push(block),
                            _ => {}
                        }
                    }
                } else if let Some(s) = content.and_then(|v| v.as_str()) {
                    text_segments.push(s.to_string());
                }
                if !text_segments.is_empty() {
                    let joined = text_segments.join("\n");
                    let (text, truncated) = truncate_text(&joined);
                    out.push(TimelineItem {
                        idx,
                        ts: ts.clone(),
                        kind: "assistant_text".into(),
                        text: Some(text),
                        truncated,
                        tool_name: None,
                        tool_use_id: None,
                        tool_input: None,
                        success: None,
                        duration_ms: None,
                        is_error: None,
                        model: model.clone(),
                        cost_usd: None,
                    });
                    idx += 1;
                }
                for block in tool_blocks {
                    let tool_name = block
                        .get("name")
                        .and_then(|v| v.as_str())
                        .map(str::to_string);
                    let tool_use_id = block.get("id").and_then(|v| v.as_str()).map(str::to_string);
                    let input = block.get("input").cloned();
                    let (input_str, input_truncated) = match input {
                        Some(v) => truncate_text(&v.to_string()),
                        None => (String::new(), false),
                    };
                    let meta = tool_use_id
                        .as_deref()
                        .and_then(|id| tool_meta.get(id))
                        .copied();
                    out.push(TimelineItem {
                        idx,
                        ts: ts.clone(),
                        kind: "tool_use".into(),
                        text: None,
                        truncated: input_truncated,
                        tool_name,
                        tool_use_id,
                        tool_input: if input_str.is_empty() {
                            None
                        } else {
                            Some(input_str)
                        },
                        success: meta.and_then(|m| m.0),
                        duration_ms: meta.and_then(|m| m.1),
                        is_error: None,
                        model: model.clone(),
                        cost_usd: None,
                    });
                    idx += 1;
                }
            }
            "ToolResult" => {
                let tool_use_id = payload
                    .get("tool_use_id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string);
                let is_error = payload.get("is_error").and_then(|v| v.as_bool());
                // Result content isn't stored in our minimal payload right
                // now (parser only kept tool_use_id + is_error). The text is
                // omitted; success badge is the signal.
                out.push(TimelineItem {
                    idx,
                    ts: ts.clone(),
                    kind: "tool_result".into(),
                    text: None,
                    truncated: false,
                    tool_name: None,
                    tool_use_id,
                    tool_input: None,
                    success: None,
                    duration_ms: None,
                    is_error,
                    model: None,
                    cost_usd: None,
                });
                idx += 1;
            }
            "PostCompact" | "PreCompact" => {
                let before = payload.get("tokens_before").and_then(|v| v.as_i64());
                let after = payload.get("tokens_after").and_then(|v| v.as_i64());
                let label = match (before, after) {
                    (Some(b), Some(a)) => format!("compacted: {b} → {a} tokens"),
                    _ => "context compaction".into(),
                };
                out.push(TimelineItem {
                    idx,
                    ts: ts.clone(),
                    kind: "compact".into(),
                    text: Some(label),
                    truncated: false,
                    tool_name: None,
                    tool_use_id: None,
                    tool_input: None,
                    success: None,
                    duration_ms: None,
                    is_error: None,
                    model: None,
                    cost_usd: None,
                });
                idx += 1;
            }
            _ => {}
        }
    }
    Ok(out)
}

pub fn cost_by_project_impl(days: i64) -> Result<Vec<BreakdownRow>> {
    let conn = db::open_default()?;
    // Group by the derived project_root so worktrees of the same project
    // collapse into a single row. children_count tells the UI when to offer
    // a click-to-expand control.
    let sql = format!(
        "SELECT {root} AS root,
                SUM(cost_usd),
                SUM(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens),
                COUNT(*),
                COUNT(DISTINCT project_path)
         FROM sessions
         WHERE started_at >= datetime('now', ?1)
         GROUP BY root
         ORDER BY 2 DESC
         LIMIT 50",
        root = PROJECT_ROOT_EXPR
    );
    let mut stmt = conn.prepare(&sql)?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg], |r| {
        Ok(BreakdownRow {
            key: r.get(0)?,
            cost_usd: r.get::<_, f64>(1)?,
            tokens: r.get::<_, i64>(2)?,
            count: r.get(3)?,
            children_count: Some(r.get::<_, i64>(4)?),
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Drill-down for "by project" rows that have multiple worktrees.
/// Returns one row per concrete `project_path` (the project root itself
/// plus each `/.claude/worktrees/<name>` variant).
pub fn project_worktrees_impl(root: &str, days: i64) -> Result<Vec<BreakdownRow>> {
    let conn = db::open_default()?;
    let pattern = format!("{root}/.claude/worktrees/%");
    let mut stmt = conn.prepare(
        "SELECT COALESCE(project_path, '(unknown)'),
                SUM(cost_usd),
                SUM(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens),
                COUNT(*)
         FROM sessions
         WHERE (project_path = ?1 OR project_path LIKE ?2)
           AND started_at >= datetime('now', ?3)
         GROUP BY project_path
         ORDER BY 2 DESC",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![root, pattern, arg], |r| {
        Ok(BreakdownRow {
            key: r.get(0)?,
            cost_usd: r.get::<_, f64>(1)?,
            tokens: r.get::<_, i64>(2)?,
            count: r.get(3)?,
            children_count: None,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn cost_by_model_impl(days: i64) -> Result<Vec<BreakdownRow>> {
    // Aggregate at the MESSAGE level. `sessions.model` is just
    // "last-seen model" and grossly mis-attributes cost in mixed-model
    // sessions (e.g. a subagent run that mixes Opus + Haiku). Each row in
    // `messages` carries the actual model that handled that turn, so summing
    // those gives the truth.
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT COALESCE(model, '(unknown)'),
                SUM(cost_usd),
                SUM(input_tokens + output_tokens + cache_read_tokens + cache_write_tokens),
                COUNT(DISTINCT session_id)
         FROM messages
         WHERE ts >= datetime('now', ?1)
         GROUP BY model
         ORDER BY 2 DESC",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg], |r| {
        Ok(BreakdownRow {
            key: r.get(0)?,
            cost_usd: r.get::<_, f64>(1)?,
            tokens: r.get::<_, i64>(2)?,
            count: r.get(3)?,
            children_count: None,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn cost_by_tool_impl(days: i64) -> Result<Vec<BreakdownRow>> {
    // Cost is attributed to tools proportionally by per-session tool_call counts.
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT tc.tool_name,
                COALESCE(SUM(s.cost_usd * 1.0 / NULLIF(s.tool_call_count, 0)), 0) AS cost_share,
                COUNT(*) AS calls
         FROM tool_calls tc
         JOIN sessions s ON s.session_id = tc.session_id
         WHERE s.started_at >= datetime('now', ?1)
         GROUP BY tc.tool_name
         ORDER BY 2 DESC",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg], |r| {
        Ok(BreakdownRow {
            key: r.get(0)?,
            cost_usd: r.get::<_, f64>(1)?,
            tokens: 0,
            count: r.get(2)?,
            children_count: None,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn daily_cost_trend_impl(days: i64) -> Result<Vec<DailyPoint>> {
    // Group by the message-level `ts` so a session spanning midnight
    // correctly contributes to both days. Grouping by session.started_at
    // would dump all of a long session's cost onto the day it started.
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT date(ts, 'localtime') AS day,
                SUM(cost_usd),
                SUM(input_tokens), SUM(output_tokens),
                SUM(cache_read_tokens), SUM(cache_write_tokens)
         FROM messages
         WHERE ts >= datetime('now', ?1)
         GROUP BY day
         ORDER BY day ASC",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg], |r| {
        Ok(DailyPoint {
            day: r.get(0)?,
            cost_usd: r.get::<_, f64>(1)?,
            input_tokens: r.get::<_, i64>(2)?,
            output_tokens: r.get::<_, i64>(3)?,
            cache_read_tokens: r.get::<_, i64>(4)?,
            cache_write_tokens: r.get::<_, i64>(5)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn cache_stats_impl() -> Result<CacheStats> {
    let conn = db::open_default()?;
    let (input, output, cache_r, cache_w): (i64, i64, i64, i64) = conn
        .query_row(
            "SELECT COALESCE(SUM(input_tokens),0),
                    COALESCE(SUM(output_tokens),0),
                    COALESCE(SUM(cache_read_tokens),0),
                    COALESCE(SUM(cache_write_tokens),0)
             FROM sessions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .unwrap_or((0, 0, 0, 0));
    let denom = (input + cache_r) as f64;
    let rate = if denom > 0.0 {
        cache_r as f64 / denom
    } else {
        0.0
    };
    Ok(CacheStats {
        overall_hit_rate: rate,
        total_input_tokens: input,
        total_cache_read_tokens: cache_r,
        total_output_tokens: output,
        total_cache_write_tokens: cache_w,
    })
}

pub fn top_sessions_impl(limit: i64, by: &str) -> Result<Vec<SessionRow>> {
    let conn = db::open_default()?;
    // by ∈ {"cost", "tools", "tokens"}
    let order = match by {
        "tools" => "tool_call_count DESC",
        "tokens" => "(input_tokens + output_tokens + cache_read_tokens) DESC",
        _ => "cost_usd DESC",
    };
    let sql = format!(
        "SELECT session_id, project_path, started_at, model, cost_usd, tool_call_count,
                input_tokens, output_tokens, cache_read_tokens
         FROM sessions ORDER BY {order} LIMIT ?1"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params![limit], |r| {
        Ok(SessionRow {
            session_id: r.get(0)?,
            project_path: r.get(1)?,
            started_at: r.get(2)?,
            model: r.get(3)?,
            cost_usd: r.get(4)?,
            tool_call_count: r.get(5)?,
            input_tokens: r.get(6)?,
            output_tokens: r.get(7)?,
            cache_read_tokens: r.get(8)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

/// Top tools by *call frequency* over the last N days. Companion data
/// for the Behavior Analysis heatmap so the card has something on its
/// right half.
pub fn top_tools_by_calls_impl(days: i64, limit: i64) -> Result<Vec<BreakdownRow>> {
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT tool_name, COUNT(*) AS calls
         FROM tool_calls
         WHERE started_at >= datetime('now', ?1)
         GROUP BY tool_name
         ORDER BY calls DESC
         LIMIT ?2",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg, limit], |r| {
        Ok(BreakdownRow {
            key: r.get(0)?,
            cost_usd: 0.0,
            tokens: 0,
            count: r.get(1)?,
            children_count: None,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn tool_heatmap_impl(days: i64) -> Result<Vec<HeatmapCell>> {
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT CAST(strftime('%w', started_at) AS INTEGER),
                CAST(strftime('%H', started_at) AS INTEGER),
                COUNT(*)
         FROM tool_calls
         WHERE started_at >= datetime('now', ?1)
         GROUP BY 1, 2",
    )?;
    let arg = format!("-{days} days");
    let rows = stmt.query_map(params![arg], |r| {
        Ok(HeatmapCell {
            day_of_week: r.get(0)?,
            hour: r.get(1)?,
            count: r.get(2)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}

pub fn file_access_impl(days: i64, limit: i64) -> Result<Vec<FileAccessRow>> {
    // Extract paths from input_summary for Read/Edit/Write tool calls.
    // input_summary is a JSON-ish string; we look for "path" or "file_path" inside.
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT input_summary, session_id
         FROM tool_calls
         WHERE tool_name IN ('Read', 'Edit', 'Write')
           AND started_at >= datetime('now', ?1)
           AND input_summary IS NOT NULL",
    )?;
    let arg = format!("-{days} days");
    let raw: Vec<(String, String)> = stmt
        .query_map(params![arg], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    use std::collections::HashMap;
    let mut by_path: HashMap<String, (i64, std::collections::HashSet<String>)> = HashMap::new();
    for (summary, sid) in raw {
        if let Some(path) = extract_path(&summary) {
            let entry = by_path
                .entry(path)
                .or_insert((0, std::collections::HashSet::new()));
            entry.0 += 1;
            entry.1.insert(sid);
        }
    }
    let mut rows: Vec<FileAccessRow> = by_path
        .into_iter()
        .map(|(path, (n, sessions))| FileAccessRow {
            path,
            access_count: n,
            sessions_seen: sessions.len() as i64,
        })
        .collect();
    rows.sort_by(|a, b| b.access_count.cmp(&a.access_count));
    rows.truncate(limit as usize);
    Ok(rows)
}

fn extract_path(summary: &str) -> Option<String> {
    // Look for "path":"..." or "file_path":"..." in the JSON-ish summary.
    for key in ["\"file_path\":\"", "\"path\":\""] {
        if let Some(start) = summary.find(key) {
            let after = &summary[start + key.len()..];
            if let Some(end) = after.find('"') {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

#[derive(Serialize)]
pub struct FileSessionUse {
    pub session_id: String,
    pub project_path: Option<String>,
    pub started_at: String,
    pub access_count: i64,
}

/// Which sessions touched a given file (Read/Edit/Write), with per-session
/// access counts. Powers the drill-down on the "Most-accessed files" panel.
pub fn file_session_uses_impl(path: &str, days: i64) -> Result<Vec<FileSessionUse>> {
    let conn = db::open_default()?;
    // We have to look inside tool_calls.input_summary because we never
    // stored a structured `file_path` column. Match the same shapes
    // extract_path() recognises (file_path / path keys).
    let needle1 = format!("\"file_path\":\"{path}\"");
    let needle2 = format!("\"path\":\"{path}\"");
    let arg = format!("-{days} days");
    let mut stmt = conn.prepare(
        "SELECT t.session_id, COUNT(*) AS n
         FROM tool_calls t
         WHERE t.tool_name IN ('Read', 'Edit', 'Write')
           AND t.started_at >= datetime('now', ?1)
           AND (t.input_summary LIKE '%' || ?2 || '%'
                OR t.input_summary LIKE '%' || ?3 || '%')
         GROUP BY t.session_id
         ORDER BY n DESC
         LIMIT 50",
    )?;
    let session_counts: Vec<(String, i64)> = stmt
        .query_map(params![arg, needle1, needle2], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?
        .filter_map(|r| r.ok())
        .collect();

    // Decorate with project_path + started_at from the sessions table.
    let mut out = Vec::with_capacity(session_counts.len());
    for (sid, n) in session_counts {
        let row: Option<(Option<String>, String)> = conn
            .query_row(
                "SELECT project_path, started_at FROM sessions WHERE session_id=?1",
                params![&sid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (project_path, started_at) = row.unwrap_or((None, String::new()));
        out.push(FileSessionUse {
            session_id: sid,
            project_path,
            started_at,
            access_count: n,
        });
    }
    Ok(out)
}

pub fn loop_warnings_impl(days: i64) -> Result<Vec<LoopWarning>> {
    let conn = db::open_default()?;
    let arg = format!("-{days} days");

    // Repeated reads (file in same session ≥ 3 times)
    let mut warnings: Vec<LoopWarning> = Vec::new();
    {
        let mut stmt = conn.prepare(
            "SELECT session_id, input_summary, COUNT(*) AS n
             FROM tool_calls
             WHERE tool_name='Read' AND started_at >= datetime('now', ?1)
               AND input_summary IS NOT NULL
             GROUP BY session_id, input_summary
             HAVING n >= 3
             ORDER BY n DESC LIMIT 30",
        )?;
        for row in stmt
            .query_map(params![arg], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .filter_map(|r| r.ok())
        {
            let (sid, summary, n) = row;
            warnings.push(LoopWarning {
                kind: "repeated_read".into(),
                session_id: sid,
                detail: extract_path(&summary).unwrap_or(summary),
                count: n,
            });
        }
    }

    // Failure clusters: a session with many failed tool calls is a thrash
    // signal even when the failing commands aren't byte-for-byte identical
    // (real users tweak args between attempts). Group by session + tool,
    // surface if ≥ 3 failures of the same tool kind.
    {
        let mut stmt = conn.prepare(
            "SELECT session_id, tool_name, COUNT(*) AS n
             FROM tool_calls
             WHERE success = 0
               AND started_at >= datetime('now', ?1)
             GROUP BY session_id, tool_name
             HAVING n >= 3
             ORDER BY n DESC LIMIT 30",
        )?;
        for row in stmt
            .query_map(params![arg], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .filter_map(|r| r.ok())
        {
            let (sid, tool, n) = row;
            warnings.push(LoopWarning {
                kind: "failure_cluster".into(),
                session_id: sid,
                detail: format!("{tool} failed {n} times"),
                count: n,
            });
        }
    }
    Ok(warnings)
}

pub fn session_detail_impl(session_id: &str) -> Result<SessionDetail> {
    let conn = db::open_default()?;
    let session = conn.query_row(
        "SELECT session_id, project_path, started_at, model, cost_usd, tool_call_count,
                input_tokens, output_tokens, cache_read_tokens
         FROM sessions WHERE session_id = ?1",
        params![session_id],
        |r| {
            Ok(SessionRow {
                session_id: r.get(0)?,
                project_path: r.get(1)?,
                started_at: r.get(2)?,
                model: r.get(3)?,
                cost_usd: r.get(4)?,
                tool_call_count: r.get(5)?,
                input_tokens: r.get(6)?,
                output_tokens: r.get(7)?,
                cache_read_tokens: r.get(8)?,
            })
        },
    )?;
    let mut stmt = conn.prepare(
        "SELECT seq, tool_name, started_at, duration_ms, success, input_summary
         FROM tool_calls
         WHERE session_id = ?1
         ORDER BY seq ASC",
    )?;
    let tool_calls = stmt
        .query_map(params![session_id], |r| {
            Ok(ToolCallDetail {
                seq: r.get(0)?,
                tool_name: r.get(1)?,
                started_at: r.get(2)?,
                duration_ms: r.get(3)?,
                success: r.get(4)?,
                input_summary: r.get(5)?,
            })
        })?
        .filter_map(|r| r.ok())
        .collect();
    Ok(SessionDetail {
        session,
        tool_calls,
    })
}

#[derive(Serialize, serde::Deserialize, Clone)]
pub struct UserSettings {
    /// "auto" | "api_key" | "subscription"
    pub user_mode: String,
    /// Display label for the plan: "free_pro" / "max5x" / "max20x" / "team" / "enterprise" / "custom".
    pub subscription_plan: String,
    /// Monthly fee the user actually pays in USD.
    pub subscription_monthly_usd: f64,
    /// Auto-detected: is there an Anthropic API key in macOS Keychain?
    pub has_api_key_in_keychain: bool,
    /// Resolved mode after applying "auto" logic. Frontend should use this.
    pub effective_mode: String,
}

pub fn get_user_settings_impl() -> Result<UserSettings> {
    let conn = db::open_default()?;
    let read = |k: &str, default: &str| -> String {
        conn.query_row(
            "SELECT value FROM user_settings WHERE key=?1",
            params![k],
            |r| r.get::<_, String>(0),
        )
        .unwrap_or_else(|_| default.to_string())
    };
    let user_mode = read("user_mode", "auto");
    let subscription_plan = read("subscription_plan", "team");
    let subscription_monthly_usd = read("subscription_monthly_usd", "200")
        .parse::<f64>()
        .unwrap_or(200.0);
    let has_api_key_in_keychain = keychain_has_anthropic_key();
    let effective_mode = match user_mode.as_str() {
        "auto" => {
            if has_api_key_in_keychain {
                "api_key"
            } else {
                "subscription"
            }
        }
        "api_key" => "api_key",
        "subscription" => "subscription",
        _ => "subscription",
    }
    .to_string();
    Ok(UserSettings {
        user_mode,
        subscription_plan,
        subscription_monthly_usd,
        has_api_key_in_keychain,
        effective_mode,
    })
}

pub fn set_user_settings_impl(s: UserSettings) -> Result<UserSettings> {
    let conn = db::open_default()?;
    let now = chrono::Utc::now().to_rfc3339();
    let put = |k: &str, v: &str| -> Result<()> {
        conn.execute(
            "INSERT INTO user_settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
            params![k, v, now],
        )?;
        Ok(())
    };
    put("user_mode", &s.user_mode)?;
    put("subscription_plan", &s.subscription_plan)?;
    put(
        "subscription_monthly_usd",
        &format!("{:.2}", s.subscription_monthly_usd),
    )?;
    get_user_settings_impl()
}

/// Best-effort macOS Keychain check for an Anthropic API key. We never
/// READ the secret — only its presence. Falls back to `false` on any
/// error or on non-macOS platforms.
fn keychain_has_anthropic_key() -> bool {
    #[cfg(target_os = "macos")]
    {
        // Common service names Claude Code may use. We check a few; the
        // exact name is implementation-defined and may change.
        const CANDIDATES: &[&str] = &["Claude Code-credentials", "anthropic-api-key", "Anthropic"];
        for service in CANDIDATES {
            let out = std::process::Command::new("security")
                .args(["find-generic-password", "-s", service])
                .output();
            if let Ok(o) = out {
                if o.status.success() {
                    return true;
                }
            }
        }
        // Also check env var as a fallback signal.
        std::env::var("ANTHROPIC_API_KEY").is_ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var("ANTHROPIC_API_KEY").is_ok()
    }
}

#[derive(Serialize)]
pub struct HookHealthRow {
    pub event_type: String,
    pub installed: bool,
    pub is_async: bool,
    pub total_events: i64,
    pub last_fired_ts: Option<String>,
}

#[derive(Serialize)]
pub struct ObserverStatus {
    /// The 16 hook events we manage, with their async flag and live
    /// fire counts from raw_events.
    pub hooks: Vec<HookHealthRow>,
    /// e.g. "$HOME/.claude/bin/observer-hook"
    pub hook_binary_path: String,
    /// "$HOME/.claude/settings.json"
    pub settings_path: String,
    pub settings_managed: bool,
    pub db_path: String,
    pub db_bytes: i64,
    pub raw_events_total: i64,
    pub sessions_total: i64,
    /// Timestamp of the most recent install / uninstall / backfill row.
    pub last_significant_action_ts: Option<String>,
}

// Must stay in lock-step with install.rs SUPPORTED_EVENTS.
const SUPPORTED_HOOK_EVENTS: &[(&str, bool)] = &[
    ("SessionStart", false),
    ("SessionEnd", false),
    ("UserPromptSubmit", false),
    ("Stop", false),
    // PreToolUse is intentionally NOT subscribed in Phase 1 (see
    // install.rs comment): docs forbid async, and we don't use the
    // blocking capability — PostToolUse already covers the same data.
    ("PostToolUse", true),
    ("PostToolUseFailure", true),
    ("SubagentStart", false),
    ("SubagentStop", false),
    ("StopFailure", false),
    ("PermissionDenied", false),
    ("PreCompact", false),
    ("PostCompact", true),
    ("CwdChanged", false),
    ("FileChanged", true),
    ("Notification", true),
];

pub fn observer_status_impl() -> Result<ObserverStatus> {
    use std::path::PathBuf;
    let conn = db::open_default()?;

    // Read live settings.json to know which hooks are actually registered.
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let settings_path = home
        .as_ref()
        .map(|h| h.join(".claude/settings.json"))
        .unwrap_or_default();
    let installed_events: std::collections::HashSet<String> =
        std::fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
            .and_then(|v| {
                v.get("hooks").and_then(|h| h.as_object()).map(|obj| {
                    obj.iter()
                        .filter(|(_, arr)| {
                            arr.as_array()
                                .map(|a| {
                                    a.iter().any(|e| {
                                        let cmd = e
                                            .get("hooks")
                                            .and_then(|h| h.as_array())
                                            .and_then(|a| a.first())
                                            .and_then(|h| h.get("command"))
                                            .and_then(|c| c.as_str())
                                            .unwrap_or("");
                                        cmd.starts_with("$HOME/.claude/bin/observer-hook")
                                    })
                                })
                                .unwrap_or(false)
                        })
                        .map(|(k, _)| k.clone())
                        .collect()
                })
            })
            .unwrap_or_default();
    let settings_managed = !installed_events.is_empty();

    // Per-event count + last fire timestamp from raw_events.
    let mut hooks = Vec::with_capacity(SUPPORTED_HOOK_EVENTS.len());
    for (name, is_async) in SUPPORTED_HOOK_EVENTS {
        let row: Option<(i64, Option<String>)> = conn
            .query_row(
                "SELECT COUNT(*), MAX(ts) FROM raw_events WHERE event_type=?1 AND source='hook'",
                params![name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let (total, last) = row.unwrap_or((0, None));
        hooks.push(HookHealthRow {
            event_type: name.to_string(),
            installed: installed_events.contains(*name),
            is_async: *is_async,
            total_events: total,
            last_fired_ts: last,
        });
    }

    let hook_binary_path = home
        .as_ref()
        .map(|h| {
            h.join(".claude/bin/observer-hook")
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_default();
    let db_path = observer_core::paths::db_path()?;
    let db_bytes = std::fs::metadata(&db_path)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let raw_events_total: i64 = conn
        .query_row("SELECT COUNT(*) FROM raw_events", [], |r| r.get(0))
        .unwrap_or(0);
    let sessions_total: i64 = conn
        .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
        .unwrap_or(0);
    let last_significant_action_ts: Option<String> = conn
        .query_row(
            "SELECT MAX(ts) FROM transparency_log WHERE action != 'insert_raw_event'",
            [],
            |r| r.get(0),
        )
        .ok()
        .flatten();

    Ok(ObserverStatus {
        hooks,
        hook_binary_path,
        settings_path: settings_path.to_string_lossy().to_string(),
        settings_managed,
        db_path: db_path.to_string_lossy().to_string(),
        db_bytes,
        raw_events_total,
        sessions_total,
        last_significant_action_ts,
    })
}

pub fn transparency_log_impl(limit: i64) -> Result<Vec<AuditRow>> {
    let conn = db::open_default()?;
    // Filter out per-event 'insert_raw_event' noise — the Hook Activity
    // panel surfaces those by counting raw_events directly. The audit log
    // is for user-visible significant actions: install, uninstall, backfill
    // summaries, hook failures, etc.
    let mut stmt = conn.prepare(
        "SELECT ts, actor, action, ok, error_msg, detail FROM transparency_log
         WHERE action != 'insert_raw_event'
         ORDER BY id DESC LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit], |r| {
        Ok(AuditRow {
            ts: r.get(0)?,
            actor: r.get(1)?,
            action: r.get(2)?,
            ok: r.get::<_, i64>(3)? == 1,
            error_msg: r.get(4)?,
            detail: r.get(5)?,
        })
    })?;
    Ok(rows.filter_map(|r| r.ok()).collect())
}
