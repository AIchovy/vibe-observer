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
    /// Synthetic event derived from JSONL `user` lines that carry
    /// `tool_result` blocks. Not part of Claude Code's hook API; the
    /// materializer uses it to back-fill `tool_calls.success`.
    ToolResult,
    /// Synthetic event derived from JSONL `user` lines that carry actual
    /// user-typed text (not just tool_result feedback). Used by the
    /// Session detail page to reconstruct the conversation.
    UserPrompt,
    // -- newly subscribed hook events (2026-05-16 ; not in JSONL) ---------
    /// User submits a prompt (realtime; before Claude processes it).
    UserPromptSubmit,
    /// A tool call returned an error path (separate from PostToolUse which
    /// only fires on success).
    PostToolUseFailure,
    /// Subagent spawned.
    SubagentStart,
    /// Subagent finished.
    SubagentStop,
    /// Claude's response failed (API error, etc.). Invisible to JSONL.
    StopFailure,
    /// Auto-mode permission classifier denied a tool call.
    PermissionDenied,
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
            EventType::ToolResult => "ToolResult",
            EventType::UserPrompt => "UserPrompt",
            EventType::UserPromptSubmit => "UserPromptSubmit",
            EventType::PostToolUseFailure => "PostToolUseFailure",
            EventType::SubagentStart => "SubagentStart",
            EventType::SubagentStop => "SubagentStop",
            EventType::StopFailure => "StopFailure",
            EventType::PermissionDenied => "PermissionDenied",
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
            "ToolResult" => EventType::ToolResult,
            "UserPrompt" => EventType::UserPrompt,
            "UserPromptSubmit" => EventType::UserPromptSubmit,
            "PostToolUseFailure" => EventType::PostToolUseFailure,
            "SubagentStart" => EventType::SubagentStart,
            "SubagentStop" => EventType::SubagentStop,
            "StopFailure" => EventType::StopFailure,
            "PermissionDenied" => EventType::PermissionDenied,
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
