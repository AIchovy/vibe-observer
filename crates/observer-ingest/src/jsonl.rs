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
    let raw: JsonlLineRaw = serde_json::from_str(line).context("invalid JSON line")?;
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
        Some("user") => {
            // Two things can live in a user line:
            //   (a) tool_result blocks — system feedback after a tool_use.
            //   (b) the user's actual typed prompt text.
            // We emit ToolResult for (a) so tool_calls.success can be filled,
            // and UserPrompt for (b) so the Session detail timeline can show
            // the conversation as it actually happened.
            for result in extract_tool_results(&raw.rest) {
                out.push(make_event_with_payload(
                    EventType::ToolResult,
                    &session_id,
                    ts,
                    &result,
                ));
            }
            if let Some(text) = extract_user_text(&raw.rest) {
                if !text.trim().is_empty() {
                    out.push(make_event_with_payload(
                        EventType::UserPrompt,
                        &session_id,
                        ts,
                        &serde_json::json!({ "text": text }),
                    ));
                }
            }
        }
        Some("tool_result") | None => {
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

/// Build a synthetic `SessionStart` event for a JSONL file that lacks one.
/// Returns `None` if we can't recover a session id from the filename, or
/// if the file is a "side file" (e.g. `subagents/agent-<id>.jsonl`) whose
/// real session_id lives in the body and points at a different session —
/// in that case the body lines are attributed to the parent and we'd only
/// be creating a phantom empty row.
pub fn synth_session_start_from_file(
    path: &std::path::Path,
    content: &str,
) -> Option<NormalizedEvent> {
    let filename_sid = path.file_stem()?.to_str()?.to_string();

    let mut body_sid: Option<String> = None;
    let mut cwd: Option<String> = None;
    let mut ts: Option<DateTime<Utc>> = None;
    for line in content.lines().take(50) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if body_sid.is_none() {
            if let Some(s) = v.get("sessionId").and_then(|x| x.as_str()) {
                body_sid = Some(s.to_string());
            }
        }
        if cwd.is_none() {
            if let Some(c) = v.get("cwd").and_then(|x| x.as_str()) {
                cwd = Some(c.to_string());
            }
        }
        if ts.is_none() {
            if let Some(t) = v.get("timestamp").and_then(|x| x.as_str()) {
                if let Ok(parsed) = DateTime::parse_from_rfc3339(t) {
                    ts = Some(parsed.with_timezone(&Utc));
                }
            }
        }
        if body_sid.is_some() && cwd.is_some() && ts.is_some() {
            break;
        }
    }

    // Subagent JSONL: file is named `agent-<hash>.jsonl` but every line
    // inside carries the parent session's UUID. Don't fabricate a phantom
    // row — the parent session row already exists (from its own JSONL) and
    // the parser will attribute these lines to it.
    if let Some(ref body) = body_sid {
        if body != &filename_sid {
            return None;
        }
    }

    let ts = ts.unwrap_or_else(Utc::now);
    let payload = serde_json::json!({
        "synthetic": true,
        "session_id": filename_sid,
        "cwd": cwd,
        "timestamp": ts.to_rfc3339(),
    });
    let session_opt = Some(filename_sid);
    let dedup_key = compute_dedup_key(
        session_opt.as_deref(),
        ts,
        EventType::SessionStart,
        &serde_json::json!({"id": "synth"}),
    );
    Some(NormalizedEvent {
        event_type: EventType::SessionStart,
        session_id: session_opt,
        ts,
        payload,
        dedup_key,
    })
}

fn extract_tool_uses(rest: &serde_json::Map<String, serde_json::Value>) -> Vec<serde_json::Value> {
    let Some(msg) = rest.get("message") else {
        return vec![];
    };
    let Some(content) = msg.get("content").and_then(|v| v.as_array()) else {
        return vec![];
    };
    content
        .iter()
        .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_use"))
        .cloned()
        .collect()
}

/// Extract the user's typed text from a `user` line. Returns None if the
/// line contains only tool_result blocks (i.e. it's system feedback, not
/// a real prompt). Concatenates multiple text segments with newlines.
fn extract_user_text(rest: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    let msg = rest.get("message")?;
    let content = msg.get("content")?;
    // Case 1: plain string content — that's a user prompt.
    if let Some(s) = content.as_str() {
        return Some(s.to_string());
    }
    // Case 2: array of blocks — only "text" blocks count as user prompt.
    let arr = content.as_array()?;
    let mut parts: Vec<String> = Vec::new();
    for block in arr {
        let ty = block.get("type").and_then(|v| v.as_str());
        if ty == Some("text") {
            if let Some(t) = block.get("text").and_then(|v| v.as_str()) {
                parts.push(t.to_string());
            }
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("\n"))
    }
}

/// Pull tool_result blocks out of a `user` line.  Each result carries the
/// originating `tool_use_id` plus an `is_error` flag — that's all we need
/// to back-fill `tool_calls.success`.
fn extract_tool_results(
    rest: &serde_json::Map<String, serde_json::Value>,
) -> Vec<serde_json::Value> {
    let Some(msg) = rest.get("message") else {
        return vec![];
    };
    let Some(content) = msg.get("content").and_then(|v| v.as_array()) else {
        return vec![];
    };
    content
        .iter()
        .filter(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_result"))
        .map(|b| {
            // Project a minimal payload to keep raw_events lean.
            serde_json::json!({
                "tool_use_id": b.get("tool_use_id").and_then(|v| v.as_str()),
                "is_error": b.get("is_error").and_then(|v| v.as_bool()).unwrap_or(false),
            })
        })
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

    #[test]
    fn synth_emits_for_regular_session_file() {
        // Parent session JSONL: filename basename matches body sessionId.
        let dir = tempfile::tempdir().unwrap();
        let path = dir
            .path()
            .join("013a36a4-1608-4c93-bfe6-e7ad404f8cd7.jsonl");
        let content = r#"{"type":"user","sessionId":"013a36a4-1608-4c93-bfe6-e7ad404f8cd7","cwd":"/p/giggle","timestamp":"2026-05-15T10:00:00Z"}"#;
        let synth = synth_session_start_from_file(&path, content);
        let synth = synth.expect("regular sessions should get a synth");
        assert_eq!(synth.event_type, EventType::SessionStart);
        assert_eq!(
            synth.session_id.as_deref(),
            Some("013a36a4-1608-4c93-bfe6-e7ad404f8cd7")
        );
        assert_eq!(
            synth.payload.get("cwd").and_then(|v| v.as_str()),
            Some("/p/giggle")
        );
    }

    #[test]
    fn synth_skipped_for_subagent_side_file() {
        // Subagent JSONL: filename basename != body sessionId (which is the
        // parent's). We must NOT emit a phantom SessionStart — the parent's
        // own JSONL covers it.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("agent-a61d40dea3fe33756.jsonl");
        let content = r#"{"type":"user","sessionId":"013a36a4-1608-4c93-bfe6-e7ad404f8cd7","agentId":"a61d40dea3fe33756","cwd":"/p/giggle","timestamp":"2026-05-15T10:00:00Z"}"#;
        let synth = synth_session_start_from_file(&path, content);
        assert!(synth.is_none(), "subagent side files must not emit a synth");
    }

    #[test]
    fn parse_user_line_with_tool_results_yields_tool_result_events() {
        let line = r#"{
            "type":"user",
            "sessionId":"s1",
            "timestamp":"2026-05-15T10:00:00Z",
            "message":{"role":"user","content":[
                {"type":"tool_result","tool_use_id":"tu_a","is_error":true,
                 "content":"ENOENT: no such file"},
                {"type":"tool_result","tool_use_id":"tu_b","is_error":false,
                 "content":"ok"}
            ]}
        }"#;
        let evts = parse_line(line).unwrap();
        assert_eq!(evts.len(), 2);
        assert_eq!(evts[0].event_type, EventType::ToolResult);
        assert_eq!(evts[1].event_type, EventType::ToolResult);
        assert_eq!(
            evts[0].payload.get("tool_use_id").and_then(|v| v.as_str()),
            Some("tu_a")
        );
        assert_eq!(
            evts[0].payload.get("is_error").and_then(|v| v.as_bool()),
            Some(true)
        );
        assert_eq!(
            evts[1].payload.get("is_error").and_then(|v| v.as_bool()),
            Some(false)
        );
    }

    #[test]
    fn parse_plain_user_text_line_yields_user_prompt() {
        let line = r#"{"type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z","message":{"role":"user","content":"plain text prompt"}}"#;
        let evts = parse_line(line).unwrap();
        assert_eq!(evts.len(), 1);
        assert_eq!(evts[0].event_type, EventType::UserPrompt);
        assert_eq!(
            evts[0].payload.get("text").and_then(|v| v.as_str()),
            Some("plain text prompt")
        );
    }

    #[test]
    fn parse_user_line_with_text_blocks_yields_user_prompt() {
        let line = r#"{
            "type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z",
            "message":{"role":"user","content":[
                {"type":"text","text":"part one"},
                {"type":"text","text":"part two"}
            ]}
        }"#;
        let evts = parse_line(line).unwrap();
        let prompts: Vec<&NormalizedEvent> = evts
            .iter()
            .filter(|e| e.event_type == EventType::UserPrompt)
            .collect();
        assert_eq!(prompts.len(), 1);
        assert_eq!(
            prompts[0].payload.get("text").and_then(|v| v.as_str()),
            Some("part one\npart two")
        );
    }

    #[test]
    fn tool_result_only_user_line_does_not_yield_user_prompt() {
        // System-feedback lines (tool_result blocks, no text blocks) MUST
        // produce ToolResult only — not a phantom empty UserPrompt.
        let line = r#"{
            "type":"user","sessionId":"s1","timestamp":"2026-05-15T10:00:00Z",
            "message":{"role":"user","content":[
                {"type":"tool_result","tool_use_id":"tu_a","is_error":false,"content":"ok"}
            ]}
        }"#;
        let evts = parse_line(line).unwrap();
        assert!(evts.iter().all(|e| e.event_type != EventType::UserPrompt));
        assert!(evts.iter().any(|e| e.event_type == EventType::ToolResult));
    }

    #[test]
    fn synth_falls_back_to_filename_when_body_has_no_session_id() {
        // Legacy / non-standard JSONL: no sessionId anywhere in the body.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("xyz.jsonl");
        let content = r#"{"type":"user","cwd":"/p/alpha","timestamp":"2026-05-15T10:00:00Z"}"#;
        let synth =
            synth_session_start_from_file(&path, content).expect("should synth from filename");
        assert_eq!(synth.session_id.as_deref(), Some("xyz"));
    }
}
