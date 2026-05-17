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
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", tmp.path());
        let p = app_support_dir().unwrap();
        assert!(p.exists());
        assert!(p.ends_with("Library/Application Support/VibeObserver"));
    }
}
