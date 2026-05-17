//! Hook install/uninstall/preview/dry-run.
//!
//! Manages Claude Code's `~/.claude/settings.json`:
//! - Append our 10 hook entries on install (no overwrite)
//! - Identify our entries by command-string prefix (`$HOME/.claude/bin/observer-hook`)
//! - Write `~/.claude/observer-manifest.json` describing what we changed
//! - Backup the original `settings.json` to a timestamped sibling on every apply

use anyhow::{Context, Result};
use chrono::Utc;
use observer_core::paths;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const MANAGED_HOOK_PREFIX: &str = "$HOME/.claude/bin/observer-hook";

/// One hook spec: event name + whether Claude Code supports `async: true`
/// for this event. We use async for purely observational events so the
/// hook write never blocks the model loop.
#[derive(Clone, Copy)]
struct HookSpec {
    name: &'static str,
    is_async: bool,
}

const SUPPORTED_EVENTS: &[HookSpec] = &[
    // Session lifecycle — sync, very low frequency.
    HookSpec {
        name: "SessionStart",
        is_async: false,
    },
    HookSpec {
        name: "SessionEnd",
        is_async: false,
    },
    // Per-turn — sync because they're rare and we may use them for control later.
    HookSpec {
        name: "UserPromptSubmit",
        is_async: false,
    },
    HookSpec {
        name: "Stop",
        is_async: false,
    },
    // High-frequency tool events.
    // NOTE: PreToolUse is intentionally OMITTED for Phase 1.
    // Claude Code docs mark PreToolUse `Async: No` (it's a blockable
    // decision hook: returns allow/deny/ask/defer). We never actually
    // use that blocking capability — observer-hook only writes a row
    // and exits — so subscribing would cost sync latency on every
    // ~5 ms tool invocation (~15 s over a busy session) for data that
    // is 1:1 redundant with PostToolUse (same tool_name / tool_input /
    // tool_use_id). Phase 2's Token Optimizer wants this slot for
    // real interception (circular-read detection etc.), at which
    // point the sync cost is justified. Until then: skipped.
    HookSpec {
        name: "PostToolUse",
        is_async: true,
    },
    HookSpec {
        name: "PostToolUseFailure",
        is_async: true,
    },
    // Subagent lifecycle — realtime visibility we previously lacked.
    HookSpec {
        name: "SubagentStart",
        is_async: false,
    },
    HookSpec {
        name: "SubagentStop",
        is_async: false,
    },
    // API/permission errors — invisible to JSONL backfill.
    HookSpec {
        name: "StopFailure",
        is_async: false,
    },
    HookSpec {
        name: "PermissionDenied",
        is_async: false,
    },
    // Compaction — PostCompact is async-capable.
    HookSpec {
        name: "PreCompact",
        is_async: false,
    },
    HookSpec {
        name: "PostCompact",
        is_async: true,
    },
    // File-system signals.
    HookSpec {
        name: "CwdChanged",
        is_async: false,
    },
    HookSpec {
        name: "FileChanged",
        is_async: true,
    },
    HookSpec {
        name: "Notification",
        is_async: true,
    },
];

fn event_names() -> Vec<&'static str> {
    SUPPORTED_EVENTS.iter().map(|s| s.name).collect()
}

#[derive(Serialize)]
pub struct InstallPreview {
    pub current_settings: serde_json::Value,
    pub planned_diff: String,
    pub claude_home_exists: bool,
}

#[derive(Serialize)]
pub struct InstallReport {
    pub ok: bool,
    pub backup_path: String,
    pub manifest_path: String,
}

#[derive(Serialize)]
pub struct UninstallReport {
    pub ok: bool,
    pub removed_hooks: usize,
}

#[derive(Serialize)]
pub struct DryRunReport {
    pub ok: bool,
    pub roundtrip_event_id: i64,
    pub error: Option<String>,
}

fn settings_path() -> Result<PathBuf> {
    Ok(paths::claude_home()?.join("settings.json"))
}

fn manifest_path() -> Result<PathBuf> {
    Ok(paths::claude_home()?.join("observer-manifest.json"))
}

fn hook_bin_target() -> Result<PathBuf> {
    if let Ok(p) = std::env::var("OBSERVER_HOOK_BIN_DEST") {
        return Ok(PathBuf::from(p));
    }
    Ok(paths::claude_home()?.join("bin").join("observer-hook"))
}

fn hook_bin_source() -> Result<PathBuf> {
    if let Ok(p) = std::env::var("OBSERVER_HOOK_BIN_SRC") {
        return Ok(PathBuf::from(p));
    }
    let me = std::env::current_exe()?;
    let dir = me.parent().context("no parent dir")?;
    Ok(dir.join("observer-hook"))
}

fn read_settings(p: &Path) -> Result<serde_json::Value> {
    if !p.exists() {
        return Ok(serde_json::json!({}));
    }
    let s = fs::read_to_string(p)?;
    Ok(serde_json::from_str(&s).unwrap_or(serde_json::json!({})))
}

fn build_hook_entry(spec: &HookSpec) -> serde_json::Value {
    let mut inner = serde_json::json!({
        "type": "command",
        "command": format!("{MANAGED_HOOK_PREFIX} {}", spec.name),
    });
    if spec.is_async {
        // Async hooks don't block the model loop. For pure observation
        // (PostToolUse / FileChanged / Notification / PostCompact /
        // PostToolUseFailure) this is essential — without it, every one
        // of the ~3 000 PostToolUse events in a busy session blocks
        // Claude until our SQLite INSERT returns.
        inner["async"] = serde_json::Value::Bool(true);
    }
    serde_json::json!({
        "matcher": ".*",
        "hooks": [inner],
    })
}

/// Tells uninstall / reconcile whether the given hook entry is one of ours,
/// independent of whether it was registered as async or not. Anything whose
/// inner command starts with our managed prefix is owned by us.
fn entry_is_ours(entry: &serde_json::Value) -> bool {
    let cmd = entry
        .get("hooks")
        .and_then(|h| h.as_array())
        .and_then(|a| a.first())
        .and_then(|h| h.get("command"))
        .and_then(|c| c.as_str())
        .unwrap_or("");
    cmd.starts_with(MANAGED_HOOK_PREFIX)
}

fn planned_with_hooks(current: &serde_json::Value) -> serde_json::Value {
    let mut next = current.clone();
    if !next.is_object() {
        next = serde_json::json!({});
    }
    let hooks = next
        .as_object_mut()
        .unwrap()
        .entry("hooks")
        .or_insert_with(|| serde_json::json!({}));
    let hooks_obj = hooks.as_object_mut().expect("hooks must be object");

    let supported: std::collections::HashSet<&str> =
        SUPPORTED_EVENTS.iter().map(|s| s.name).collect();

    // First pass: in EVERY event slot, drop any prior managed entry. This
    // handles upgrades that REMOVE a hook (e.g. PreToolUse leaving the
    // supported set) — those slots get our hook stripped out, and become
    // empty if no third-party owned them.
    for (_event, val) in hooks_obj.iter_mut() {
        if let Some(arr) = val.as_array_mut() {
            arr.retain(|e| !entry_is_ours(e));
        }
    }

    // Second pass: re-insert managed entries for events we still subscribe to.
    for spec in SUPPORTED_EVENTS {
        let arr = hooks_obj
            .entry(spec.name)
            .or_insert_with(|| serde_json::json!([]));
        if let Some(a) = arr.as_array_mut() {
            a.push(build_hook_entry(spec));
        }
    }

    // Third pass: drop now-empty event slots, but only for events that we
    // no longer support (so we don't accidentally nuke a third-party event
    // slot that just happens to be empty).
    hooks_obj.retain(|event, val| {
        if supported.contains(event.as_str()) {
            return true;
        }
        match val.as_array() {
            Some(a) => !a.is_empty(),
            None => true,
        }
    });

    next
}

pub fn preview() -> Result<InstallPreview> {
    let path = settings_path()?;
    let current = read_settings(&path)?;
    let planned = planned_with_hooks(&current);
    let diff = diff_json(&current, &planned);
    Ok(InstallPreview {
        current_settings: current,
        planned_diff: diff,
        claude_home_exists: paths::claude_home()?.exists(),
    })
}

fn diff_json(a: &serde_json::Value, b: &serde_json::Value) -> String {
    let a_s = serde_json::to_string_pretty(a).unwrap_or_default();
    let b_s = serde_json::to_string_pretty(b).unwrap_or_default();
    if a_s == b_s {
        return "(no changes)".into();
    }
    let mut out = String::new();
    out.push_str("--- current\n+++ planned\n");
    for line in b_s.lines() {
        out.push_str("+ ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Lightweight startup pass: if Observer has been installed before (manifest
/// exists), make sure the live `settings.json` matches the current
/// SUPPORTED_EVENTS list (new events added, async flags flipped, etc.). For
/// a fresh user (no manifest) this is a no-op — they must explicitly accept
/// the Welcome flow.
///
/// Returns Ok(true) if anything changed, Ok(false) if already current,
/// Err on I/O / parse failures.
pub fn reconcile_if_installed() -> Result<bool> {
    let manifest = manifest_path()?;
    if !manifest.exists() {
        return Ok(false);
    }
    let path = settings_path()?;
    let current = read_settings(&path)?;
    let next = planned_with_hooks(&current);
    if serde_json::to_string(&current).ok() == serde_json::to_string(&next).ok() {
        return Ok(false);
    }
    // Write through apply() so we keep the same backup + manifest discipline.
    apply()?;
    Ok(true)
}

pub fn apply() -> Result<InstallReport> {
    let path = settings_path()?;
    let claude = paths::claude_home()?;
    fs::create_dir_all(&claude)?;

    let backup = claude.join(format!(
        "settings.json.observer-backup-{}",
        Utc::now().to_rfc3339().replace(':', "-")
    ));
    if path.exists() {
        fs::copy(&path, &backup)?;
    }

    let current = read_settings(&path)?;
    let next = planned_with_hooks(&current);
    fs::write(&path, serde_json::to_string_pretty(&next)?)?;

    // Deploy binary
    let dest = hook_bin_target()?;
    fs::create_dir_all(dest.parent().unwrap())?;
    let src = hook_bin_source()?;
    if src.exists() {
        fs::copy(&src, &dest)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = fs::metadata(&dest)?.permissions();
            perm.set_mode(0o755);
            fs::set_permissions(&dest, perm)?;
        }
    }

    let manifest = serde_json::json!({
        "installed_at": Utc::now().to_rfc3339(),
        "hook_bin": dest,
        "settings_backup": backup,
        "hooks_owned": event_names(),
        "command_prefix": MANAGED_HOOK_PREFIX,
    });
    let mp = manifest_path()?;
    fs::write(&mp, serde_json::to_string_pretty(&manifest)?)?;

    Ok(InstallReport {
        ok: true,
        backup_path: backup.to_string_lossy().to_string(),
        manifest_path: mp.to_string_lossy().to_string(),
    })
}

pub fn uninstall() -> Result<UninstallReport> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(UninstallReport {
            ok: true,
            removed_hooks: 0,
        });
    }
    let mut current = read_settings(&path)?;
    let mut removed = 0usize;
    if let Some(hooks) = current.get_mut("hooks").and_then(|v| v.as_object_mut()) {
        for (_event, val) in hooks.iter_mut() {
            if let Some(arr) = val.as_array_mut() {
                let before = arr.len();
                arr.retain(|entry| !entry_is_ours(entry));
                removed += before - arr.len();
            }
        }
        // Drop empty arrays.
        hooks.retain(|_, v| v.as_array().map(|a| !a.is_empty()).unwrap_or(true));
        if hooks.is_empty() {
            current.as_object_mut().unwrap().remove("hooks");
        }
    }
    fs::write(&path, serde_json::to_string_pretty(&current)?)?;
    let _ = fs::remove_file(manifest_path()?);
    let _ = fs::remove_file(hook_bin_target()?);
    Ok(UninstallReport {
        ok: true,
        removed_hooks: removed,
    })
}

pub fn dry_run() -> Result<DryRunReport> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let hook = hook_bin_target()?;
    if !hook.exists() {
        return Ok(DryRunReport {
            ok: false,
            roundtrip_event_id: 0,
            error: Some(format!("hook binary not found at {}", hook.display())),
        });
    }
    let probe_session = format!("_dryrun_{}", uuid_like());
    let payload = serde_json::json!({
        "session_id": probe_session,
        "timestamp": Utc::now().to_rfc3339(),
    });
    let mut child = Command::new(&hook)
        .arg("PostToolUse")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(payload.to_string().as_bytes())?;
    let status = child.wait()?;
    if !status.success() {
        return Ok(DryRunReport {
            ok: false,
            roundtrip_event_id: 0,
            error: Some(format!("hook exited {status:?}")),
        });
    }
    let conn = observer_core::db::open_default()?;
    let id: Option<i64> = conn
        .query_row(
            "SELECT id FROM raw_events WHERE session_id = ?1 ORDER BY id DESC LIMIT 1",
            rusqlite::params![probe_session],
            |r| r.get(0),
        )
        .ok();
    if let Some(id) = id {
        let _ = conn.execute(
            "DELETE FROM raw_events WHERE id = ?1",
            rusqlite::params![id],
        );
        Ok(DryRunReport {
            ok: true,
            roundtrip_event_id: id,
            error: None,
        })
    } else {
        Ok(DryRunReport {
            ok: false,
            roundtrip_event_id: 0,
            error: Some("hook ran but no row appeared in raw_events".into()),
        })
    }
}

fn uuid_like() -> String {
    let n = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    format!("{n:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Mutex;

    // Serialize env-var mutations across tests in this module.
    static ENV_LOCK: Mutex<()> = Mutex::new(());

    struct Guarded<'a> {
        _g: std::sync::MutexGuard<'a, ()>,
        _tmp: tempfile::TempDir,
    }

    fn isolate_home() -> Guarded<'static> {
        // Recover poisoned lock — a panic in another test shouldn't break us.
        let g = match ENV_LOCK.lock() {
            Ok(g) => g,
            Err(p) => p.into_inner(),
        };
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", tmp.path());
        std::env::remove_var("OBSERVER_HOOK_BIN_DEST");
        std::env::remove_var("OBSERVER_HOOK_BIN_SRC");
        Guarded { _g: g, _tmp: tmp }
    }

    fn home_path() -> std::path::PathBuf {
        std::env::var_os("HOME")
            .map(std::path::PathBuf::from)
            .unwrap()
    }

    #[test]
    fn preview_with_no_existing_settings_returns_planned_diff() {
        let _g = isolate_home();
        let p = preview().unwrap();
        assert!(!p.planned_diff.contains("(no changes)"));
        assert!(p.planned_diff.contains("PostToolUse"));
    }

    #[test]
    fn apply_then_uninstall_restores_no_managed_hooks() {
        let _g = isolate_home();
        let home = home_path();
        let fake_src = home.join("fake-hook");
        std::fs::write(&fake_src, "#!/bin/sh\nexit 0\n").unwrap();
        let mut perm = std::fs::metadata(&fake_src).unwrap().permissions();
        perm.set_mode(0o755);
        std::fs::set_permissions(&fake_src, perm).unwrap();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", &fake_src);

        let r = apply().unwrap();
        assert!(r.ok);
        let settings = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
        assert!(settings.contains("observer-hook PostToolUse"));

        let u = uninstall().unwrap();
        assert!(u.ok);
        // 15 events subscribed (was 10; +6 new − 1 PreToolUse drop = 15).
        assert!(u.removed_hooks >= 15);
        let after = std::fs::read_to_string(home.join(".claude/settings.json")).unwrap();
        assert!(!after.contains("observer-hook"));
    }

    #[test]
    fn high_frequency_observation_hooks_are_async() {
        let _g = isolate_home();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");
        apply().unwrap();
        let raw = std::fs::read_to_string(home_path().join(".claude/settings.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&raw).unwrap();
        let hooks = v.get("hooks").and_then(|h| h.as_object()).unwrap();

        // PostToolUse / PostToolUseFailure / FileChanged / Notification /
        // PostCompact must all carry async:true so they don't block Claude.
        for ev in [
            "PostToolUse",
            "PostToolUseFailure",
            "FileChanged",
            "Notification",
            "PostCompact",
        ] {
            let entry = hooks
                .get(ev)
                .and_then(|a| a.as_array())
                .and_then(|a| a.iter().find(|e| entry_is_ours(e)))
                .unwrap_or_else(|| panic!("{ev}: no managed entry"));
            let inner = entry
                .get("hooks")
                .and_then(|h| h.as_array())
                .and_then(|a| a.first())
                .unwrap();
            assert_eq!(
                inner.get("async").and_then(|b| b.as_bool()),
                Some(true),
                "{ev} must be async"
            );
        }
        // SessionStart / Stop are SYNCHRONOUS — they're potentially
        // blockable so we don't want async on them. (PreToolUse isn't
        // even subscribed in Phase 1.)
        for ev in ["SessionStart", "Stop"] {
            let entry = hooks
                .get(ev)
                .and_then(|a| a.as_array())
                .and_then(|a| a.iter().find(|e| entry_is_ours(e)))
                .unwrap();
            let inner = entry
                .get("hooks")
                .and_then(|h| h.as_array())
                .and_then(|a| a.first())
                .unwrap();
            assert!(inner.get("async").is_none(), "{ev} must NOT be async");
        }
    }

    #[test]
    fn new_event_types_are_registered() {
        let _g = isolate_home();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");
        apply().unwrap();
        let raw = std::fs::read_to_string(home_path().join(".claude/settings.json")).unwrap();
        for ev in [
            "UserPromptSubmit",
            "PostToolUseFailure",
            "SubagentStart",
            "SubagentStop",
            "StopFailure",
            "PermissionDenied",
        ] {
            assert!(raw.contains(&format!("observer-hook {ev}")), "missing {ev}");
        }
    }

    #[test]
    fn reconcile_is_noop_when_no_manifest() {
        let _g = isolate_home();
        // No manifest = treat as "never installed"; reconcile must not touch
        // anything.
        let changed = reconcile_if_installed().unwrap();
        assert!(!changed);
        assert!(!home_path().join(".claude/settings.json").exists());
    }

    #[test]
    fn reconcile_upgrades_existing_installation_to_new_events() {
        let _g = isolate_home();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");
        // Simulate an older install: only the 5 original events present, all
        // sync. The manifest must exist for reconcile to run.
        let claude = home_path().join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        let old = serde_json::json!({
            "hooks": {
                "SessionStart": [{"matcher": ".*", "hooks": [{"type": "command",
                    "command": format!("{MANAGED_HOOK_PREFIX} SessionStart")}]}],
                "PostToolUse":  [{"matcher": ".*", "hooks": [{"type": "command",
                    "command": format!("{MANAGED_HOOK_PREFIX} PostToolUse")}]}],
            }
        });
        std::fs::write(
            claude.join("settings.json"),
            serde_json::to_string_pretty(&old).unwrap(),
        )
        .unwrap();
        std::fs::write(
            claude.join("observer-manifest.json"),
            r#"{"hooks_owned":["SessionStart","PostToolUse"]}"#,
        )
        .unwrap();

        let changed = reconcile_if_installed().unwrap();
        assert!(changed, "reconcile should have detected drift");

        let after = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        // New events are now present.
        assert!(after.contains("UserPromptSubmit"));
        assert!(after.contains("PostToolUseFailure"));
        assert!(after.contains("StopFailure"));
        // PostToolUse upgraded to async.
        let v: serde_json::Value = serde_json::from_str(&after).unwrap();
        let inner = v.pointer("/hooks/PostToolUse/0/hooks/0").unwrap();
        assert_eq!(inner.get("async").and_then(|b| b.as_bool()), Some(true));
    }

    #[test]
    fn reconcile_strips_removed_events_but_keeps_third_party() {
        let _g = isolate_home();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");
        let claude = home_path().join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        // Simulate an older install: PreToolUse is OWNED by Observer, and a
        // third-party tool ALSO has a PreToolUse hook alongside.
        let old = serde_json::json!({
            "hooks": {
                "PreToolUse": [
                    {"matcher": ".*", "hooks": [{"type": "command",
                        "command": format!("{MANAGED_HOOK_PREFIX} PreToolUse")}]},
                    {"matcher": ".*", "hooks": [{"type": "command",
                        "command": "/usr/local/bin/other-tool"}]},
                ],
                "PostToolUse": [{"matcher": ".*", "hooks": [{"type": "command",
                    "command": format!("{MANAGED_HOOK_PREFIX} PostToolUse")}]}],
            }
        });
        std::fs::write(
            claude.join("settings.json"),
            serde_json::to_string_pretty(&old).unwrap(),
        )
        .unwrap();
        std::fs::write(
            claude.join("observer-manifest.json"),
            r#"{"hooks_owned":["PreToolUse","PostToolUse"]}"#,
        )
        .unwrap();

        let changed = reconcile_if_installed().unwrap();
        assert!(changed);

        let after_raw = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&after_raw).unwrap();
        let pre = v.pointer("/hooks/PreToolUse").and_then(|a| a.as_array());
        // PreToolUse slot must still exist (third-party owns it) but must
        // no longer contain any Observer-managed entry.
        let arr = pre.expect("third-party PreToolUse hook must be preserved");
        assert_eq!(arr.len(), 1, "only the third-party hook should remain");
        assert!(!entry_is_ours(&arr[0]));
        // PostToolUse stays — and now async.
        let post_async = v
            .pointer("/hooks/PostToolUse/0/hooks/0/async")
            .and_then(|b| b.as_bool());
        assert_eq!(post_async, Some(true));
    }

    #[test]
    fn reconcile_drops_pretooluse_slot_entirely_when_only_ours_was_there() {
        let _g = isolate_home();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");
        let claude = home_path().join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        let old = serde_json::json!({
            "hooks": {
                "PreToolUse": [{"matcher": ".*", "hooks": [{"type": "command",
                    "command": format!("{MANAGED_HOOK_PREFIX} PreToolUse")}]}],
            }
        });
        std::fs::write(
            claude.join("settings.json"),
            serde_json::to_string_pretty(&old).unwrap(),
        )
        .unwrap();
        std::fs::write(claude.join("observer-manifest.json"), "{}").unwrap();

        reconcile_if_installed().unwrap();
        let after = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&after).unwrap();
        // PreToolUse key should be entirely gone — Observer removed itself
        // and nothing else owned it.
        assert!(
            v.pointer("/hooks/PreToolUse").is_none(),
            "empty unsupported event slot should be dropped"
        );
    }

    #[test]
    fn apply_preserves_other_tools_hooks() {
        let _g = isolate_home();
        let home = home_path();
        let claude = home.join(".claude");
        std::fs::create_dir_all(&claude).unwrap();
        std::fs::write(
            claude.join("settings.json"),
            r#"{"hooks":{"PostToolUse":[{"matcher":".*","hooks":[{"type":"command","command":"/usr/local/bin/other-tool"}]}]}}"#,
        )
        .unwrap();
        // Source path doesn't exist — apply should skip the copy gracefully.
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", "/nonexistent-skip");

        apply().unwrap();
        let merged = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        assert!(merged.contains("/usr/local/bin/other-tool"));
        assert!(merged.contains("observer-hook PostToolUse"));

        uninstall().unwrap();
        let after = std::fs::read_to_string(claude.join("settings.json")).unwrap();
        assert!(after.contains("/usr/local/bin/other-tool"));
        assert!(!after.contains("observer-hook"));
    }
}
