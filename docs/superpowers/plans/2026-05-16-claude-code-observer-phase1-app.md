# Claude Code Observer — Phase 1 Plan 2: Tauri App + Onboarding

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Build the Tauri 2 application shell, install/uninstall flow for Claude Code hook configuration, transparency panel UI, and quasi-realtime SQLite-driven data refresh — without yet building the 4 Dashboard sections (those are Plan 3).

**Architecture:** New `observer-app` crate is the Tauri 2 backend (Rust). A Vite+React+TS frontend lives at the workspace root `src/` directory and renders three pages: Welcome (onboarding), Transparency (audit log + hook list + uninstall), and a Dashboard placeholder. Tauri commands wrap `observer-core` queries. A `notify`-based FSEvents watcher on `observer.db-wal` plus a 2 s polling tick pushes refresh events to the frontend through `tauri::Emitter`.

**Tech Stack:** tauri 2.x (Rust + JS), Vite 5, React 18, TypeScript 5, Tailwind CSS 3, shadcn/ui, framer-motion, react-icons, react-query 5, `notify` crate 6.x.

**Plan 3 follows:** Dashboard 4-sections + session detail + macOS packaging.

---

## Task 1: observer-app crate (Tauri 2 Rust scaffold)

**Files:**
- Modify: workspace `Cargo.toml` (add member)
- Create: `crates/observer-app/Cargo.toml`
- Create: `crates/observer-app/build.rs`
- Create: `crates/observer-app/tauri.conf.json`
- Create: `crates/observer-app/src/main.rs`
- Create: `crates/observer-app/src/lib.rs`
- Create: `crates/observer-app/capabilities/default.json`
- Create: `crates/observer-app/icons/icon.png` (placeholder 1×1 PNG)

- [ ] **Step 1: Add observer-app to workspace `Cargo.toml`**

Append to workspace `members`:

```toml
members = ["crates/observer-core", "crates/observer-hook", "crates/observer-ingest", "crates/observer-app"]
```

Add to `[workspace.dependencies]`:

```toml
tauri = { version = "2", features = [] }
tauri-build = { version = "2", features = [] }
notify = "6"
serde_repr = "0.1"
```

- [ ] **Step 2: Write `crates/observer-app/Cargo.toml`**

```toml
[package]
name = "observer-app"
version.workspace = true
edition.workspace = true

[lib]
name = "observer_app_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[build-dependencies]
tauri-build.workspace = true

[dependencies]
observer-core = { path = "../observer-core" }
observer-ingest = { path = "../observer-ingest" }
tauri = { workspace = true, features = ["macos-private-api"] }
anyhow.workspace = true
serde.workspace = true
serde_json.workspace = true
chrono.workspace = true
rusqlite.workspace = true
notify.workspace = true
```

- [ ] **Step 3: Write `crates/observer-app/build.rs`**

```rust
fn main() {
    tauri_build::build();
}
```

- [ ] **Step 4: Write `crates/observer-app/tauri.conf.json`**

```json
{
  "$schema": "../../node_modules/@tauri-apps/cli/schema.json",
  "productName": "VibeObserver",
  "version": "0.1.0",
  "identifier": "com.vibeobserver.app",
  "build": {
    "frontendDist": "../../dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "pnpm dev",
    "beforeBuildCommand": "pnpm build"
  },
  "app": {
    "windows": [
      {
        "title": "Vibe Observer",
        "width": 1280,
        "height": 800,
        "minWidth": 960,
        "minHeight": 600,
        "resizable": true
      }
    ],
    "security": {
      "csp": null
    }
  },
  "bundle": {
    "active": true,
    "targets": "app",
    "icon": ["icons/icon.png"],
    "macOS": {
      "minimumSystemVersion": "12.0"
    }
  }
}
```

- [ ] **Step 5: Write `crates/observer-app/capabilities/default.json`**

```json
{
  "$schema": "../../../node_modules/@tauri-apps/cli/schema.json",
  "identifier": "default",
  "description": "Default capability for VibeObserver",
  "windows": ["main"],
  "permissions": [
    "core:default",
    "core:window:default",
    "core:event:default"
  ]
}
```

- [ ] **Step 6: Add minimal `icons/icon.png` (1×1 placeholder)**

Run:
```bash
mkdir -p crates/observer-app/icons
printf '\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00\x1f\x15\xc4\x89\x00\x00\x00\rIDATx\x9cc\xf8\xff\xff?\x00\x05\xfe\x02\xfe\xa75\x81\x84\x00\x00\x00\x00IEND\xaeB`\x82' > crates/observer-app/icons/icon.png
```

- [ ] **Step 7: Write `crates/observer-app/src/lib.rs`**

```rust
//! Tauri 2 entrypoint exposed as a library so platform binaries (main.rs)
//! and mobile entrypoints can share the same setup.

use observer_core::{db, pricing};

mod commands;

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            // Apply embedded pricing on startup (idempotent).
            if let Ok(conn) = db::open_default() {
                if let Ok(p) = pricing::embedded() {
                    let _ = pricing::sync_into_db(&conn, &p);
                }
            }
            // Spawn the realtime watcher (Task 6).
            commands::realtime::spawn(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_summary,
            commands::list_recent_sessions,
            commands::get_transparency_log,
            commands::hook_install_preview,
            commands::hook_install_apply,
            commands::hook_uninstall,
            commands::dry_run_check,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 8: Write `crates/observer-app/src/main.rs`**

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    observer_app_lib::run();
}
```

- [ ] **Step 9: Create stub `commands/mod.rs` so the build succeeds**

```bash
mkdir -p crates/observer-app/src/commands
```

Create `crates/observer-app/src/commands/mod.rs`:

```rust
//! Tauri commands. Real bodies arrive in later tasks; for Task 1 we just
//! satisfy the invoke_handler.

pub mod realtime;

use serde::Serialize;

#[derive(Serialize)]
pub struct Stub {
    pub ok: bool,
}

#[tauri::command]
pub fn get_summary() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn list_recent_sessions() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn get_transparency_log() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn hook_install_preview() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn hook_install_apply() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn hook_uninstall() -> Stub { Stub { ok: false } }
#[tauri::command]
pub fn dry_run_check() -> Stub { Stub { ok: false } }
```

Create `crates/observer-app/src/commands/realtime.rs`:

```rust
use tauri::AppHandle;
pub fn spawn(_handle: AppHandle) {
    // Filled in Task 6.
}
```

- [ ] **Step 10: Verify build**

Run: `cargo build -p observer-app`
Expected: clean build (Tauri + observer-core deps compile).

- [ ] **Step 11: Commit**

```bash
git add Cargo.toml Cargo.lock crates/observer-app/
git commit -m "feat(app): observer-app crate, Tauri 2 scaffold, command stubs"
```

---

## Task 2: Frontend scaffold (Vite + React + TS + Tailwind)

**Files:**
- Create: workspace-root `package.json`
- Create: `vite.config.ts`
- Create: `tsconfig.json`
- Create: `tailwind.config.ts`
- Create: `postcss.config.js`
- Create: `index.html`
- Create: `src/main.tsx`
- Create: `src/App.tsx`
- Create: `src/styles.css`

- [ ] **Step 1: Write `package.json`**

```json
{
  "name": "vibe-observer-frontend",
  "version": "0.1.0",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite",
    "build": "tsc --noEmit && vite build",
    "preview": "vite preview",
    "tauri": "tauri"
  },
  "dependencies": {
    "@tanstack/react-query": "^5",
    "@tauri-apps/api": "^2",
    "framer-motion": "^11",
    "react": "^18",
    "react-dom": "^18",
    "react-icons": "^5"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^2",
    "@types/node": "^20",
    "@types/react": "^18",
    "@types/react-dom": "^18",
    "@vitejs/plugin-react": "^4",
    "autoprefixer": "^10",
    "postcss": "^8",
    "tailwindcss": "^3",
    "typescript": "^5",
    "vite": "^5"
  }
}
```

- [ ] **Step 2: Run `pnpm install`**

Run: `pnpm install`
Expected: lockfile created, node_modules populated.

- [ ] **Step 3: Write `vite.config.ts`**

```ts
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
});
```

- [ ] **Step 4: Write `tsconfig.json`**

```json
{
  "compilerOptions": {
    "target": "ES2022",
    "lib": ["ES2022", "DOM", "DOM.Iterable"],
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "jsx": "react-jsx",
    "strict": true,
    "noUnusedLocals": true,
    "noFallthroughCasesInSwitch": true,
    "esModuleInterop": true,
    "skipLibCheck": true,
    "resolveJsonModule": true,
    "isolatedModules": true,
    "allowImportingTsExtensions": false,
    "noEmit": true,
    "baseUrl": ".",
    "paths": {
      "@/*": ["./src/*"]
    }
  },
  "include": ["src", "vite.config.ts", "tailwind.config.ts"]
}
```

- [ ] **Step 5: Write Tailwind config**

`tailwind.config.ts`:

```ts
import type { Config } from "tailwindcss";

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        background: "hsl(var(--background))",
        foreground: "hsl(var(--foreground))",
        muted: "hsl(var(--muted))",
        "muted-foreground": "hsl(var(--muted-foreground))",
        border: "hsl(var(--border))",
        primary: "hsl(var(--primary))",
        "primary-foreground": "hsl(var(--primary-foreground))",
        destructive: "hsl(var(--destructive))",
      },
    },
  },
  plugins: [],
} satisfies Config;
```

`postcss.config.js`:

```js
export default {
  plugins: { tailwindcss: {}, autoprefixer: {} },
};
```

- [ ] **Step 6: Write `index.html`**

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Vibe Observer</title>
  </head>
  <body>
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

- [ ] **Step 7: Write `src/styles.css`**

```css
@tailwind base;
@tailwind components;
@tailwind utilities;

:root {
  --background: 0 0% 100%;
  --foreground: 222.2 47.4% 11.2%;
  --muted: 210 40% 96.1%;
  --muted-foreground: 215.4 16.3% 46.9%;
  --border: 214.3 31.8% 91.4%;
  --primary: 222.2 47.4% 11.2%;
  --primary-foreground: 210 40% 98%;
  --destructive: 0 84.2% 60.2%;
}
@media (prefers-color-scheme: dark) {
  :root {
    --background: 222.2 47.4% 6%;
    --foreground: 210 40% 98%;
    --muted: 217.2 32.6% 17.5%;
    --muted-foreground: 215 20.2% 65.1%;
    --border: 217.2 32.6% 17.5%;
    --primary: 210 40% 98%;
    --primary-foreground: 222.2 47.4% 11.2%;
    --destructive: 0 62.8% 30.6%;
  }
}

html, body, #root { height: 100%; }
body {
  margin: 0;
  background: hsl(var(--background));
  color: hsl(var(--foreground));
  font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", system-ui, sans-serif;
}
```

- [ ] **Step 8: Write `src/main.tsx`**

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import App from "./App";
import "./styles.css";

const qc = new QueryClient({
  defaultOptions: { queries: { staleTime: 1500, refetchOnWindowFocus: false } },
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <QueryClientProvider client={qc}>
      <App />
    </QueryClientProvider>
  </React.StrictMode>,
);
```

- [ ] **Step 9: Write minimal `src/App.tsx` (Task 4 will replace)**

```tsx
export default function App() {
  return (
    <main className="p-8">
      <h1 className="text-2xl font-semibold">Vibe Observer</h1>
      <p className="text-muted-foreground mt-2">Booting…</p>
    </main>
  );
}
```

- [ ] **Step 10: Build the frontend**

Run: `pnpm build`
Expected: `dist/index.html` exists.

- [ ] **Step 11: Commit**

```bash
git add package.json pnpm-lock.yaml vite.config.ts tsconfig.json tailwind.config.ts postcss.config.js index.html src/
git commit -m "feat(ui): Vite+React+TS+Tailwind frontend scaffold"
```

---

## Task 3: Query commands (replace stubs)

**Files:**
- Modify: `crates/observer-app/src/commands/mod.rs`
- Create: `crates/observer-app/src/commands/queries.rs`

- [ ] **Step 1: Write `commands/queries.rs`**

```rust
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
        .query_row("SELECT COALESCE(SUM(cost_usd),0) FROM sessions", [], |r| r.get(0))
        .unwrap_or(0.0);
    let today_cost_usd: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost_usd),0) FROM sessions
             WHERE date(started_at) = date('now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0.0);
    let month_cost_usd: f64 = conn
        .query_row(
            "SELECT COALESCE(SUM(cost_usd),0) FROM sessions
             WHERE strftime('%Y-%m', started_at) = strftime('%Y-%m', 'now', 'localtime')",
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
            "SELECT COALESCE(SUM(input_tokens+output_tokens+cache_read_tokens),0) FROM sessions
             WHERE date(started_at) = date('now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let month_tokens: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(input_tokens+output_tokens+cache_read_tokens),0) FROM sessions
             WHERE strftime('%Y-%m', started_at) = strftime('%Y-%m', 'now', 'localtime')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    Ok(Summary {
        today_cost_usd, month_cost_usd, total_cost_usd,
        total_sessions, total_projects, today_tokens, month_tokens,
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

pub fn transparency_log_impl(limit: i64) -> Result<Vec<AuditRow>> {
    let conn = db::open_default()?;
    let mut stmt = conn.prepare(
        "SELECT ts, actor, action, ok, error_msg, detail FROM transparency_log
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
```

- [ ] **Step 2: Replace stubs in `commands/mod.rs`**

```rust
//! Tauri commands.

pub mod realtime;
pub mod queries;

use queries::{Summary, SessionRow, AuditRow};

fn map_err<E: std::fmt::Display>(e: E) -> String { format!("{e}") }

#[tauri::command]
pub fn get_summary() -> Result<Summary, String> {
    queries::summary_impl().map_err(map_err)
}

#[tauri::command]
pub fn list_recent_sessions(limit: Option<i64>) -> Result<Vec<SessionRow>, String> {
    queries::list_recent_sessions_impl(limit.unwrap_or(20)).map_err(map_err)
}

#[tauri::command]
pub fn get_transparency_log(limit: Option<i64>) -> Result<Vec<AuditRow>, String> {
    queries::transparency_log_impl(limit.unwrap_or(100)).map_err(map_err)
}

#[tauri::command]
pub fn hook_install_preview() -> Result<crate::install::InstallPreview, String> {
    crate::install::preview().map_err(map_err)
}
#[tauri::command]
pub fn hook_install_apply() -> Result<crate::install::InstallReport, String> {
    crate::install::apply().map_err(map_err)
}
#[tauri::command]
pub fn hook_uninstall() -> Result<crate::install::UninstallReport, String> {
    crate::install::uninstall().map_err(map_err)
}
#[tauri::command]
pub fn dry_run_check() -> Result<crate::install::DryRunReport, String> {
    crate::install::dry_run().map_err(map_err)
}
```

- [ ] **Step 3: Add `install` module stub (Task 4 implements)**

Create `crates/observer-app/src/install.rs`:

```rust
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)] pub struct InstallPreview { pub current_settings: serde_json::Value, pub planned_diff: String, pub claude_home_exists: bool }
#[derive(Serialize)] pub struct InstallReport  { pub ok: bool, pub backup_path: String, pub manifest_path: String }
#[derive(Serialize)] pub struct UninstallReport { pub ok: bool, pub removed_hooks: usize }
#[derive(Serialize)] pub struct DryRunReport   { pub ok: bool, pub roundtrip_event_id: i64, pub error: Option<String> }

pub fn preview() -> Result<InstallPreview> { anyhow::bail!("not implemented yet") }
pub fn apply() -> Result<InstallReport> { anyhow::bail!("not implemented yet") }
pub fn uninstall() -> Result<UninstallReport> { anyhow::bail!("not implemented yet") }
pub fn dry_run() -> Result<DryRunReport> { anyhow::bail!("not implemented yet") }
```

Add `pub mod install;` to `lib.rs`.

- [ ] **Step 4: Verify**

Run: `cargo build -p observer-app`
Expected: clean.

- [ ] **Step 5: Commit**

```bash
git add crates/observer-app/src/
git commit -m "feat(app): query commands for summary/sessions/transparency"
```

---

## Task 4: Hook install/uninstall — full implementation

**Files:**
- Modify: `crates/observer-app/src/install.rs`

- [ ] **Step 1: Implement install module**

Replace `crates/observer-app/src/install.rs` with the full body. Behaviour:

- `preview()`: reads `~/.claude/settings.json` (or treats missing as `{}`), produces a JSON-diff (text) of what hooks will be added.
- `apply()`: writes a `.observer-backup-<RFC3339>` backup, merges hooks into `settings.json`, copies the binary to `~/.claude/bin/observer-hook` (from the running app's bundle path; if env var `OBSERVER_HOOK_BIN` is set, use that — used in tests), writes `~/.claude/observer-manifest.json` describing what we changed.
- `uninstall()`: reads the manifest, removes only the entries we own, restores `settings.json`.
- `dry_run()`: spawns `~/.claude/bin/observer-hook PostToolUse` with stdin = test payload `{"session_id":"_dryrun_<rnd>","timestamp":"...Z"}`, then queries the DB to confirm a row appeared with that session_id; deletes it.

Full body — see `docs/superpowers/specs/2026-05-15-claude-code-observer-phase1-design.md` §5.3, §5.4, §5.5 for the rules. Reference SQL and JSON shapes:

```rust
use anyhow::{Context, Result};
use chrono::Utc;
use observer_core::paths;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

const MANAGED_HOOK_PREFIX: &str = "$HOME/.claude/bin/observer-hook";
const SUPPORTED_EVENTS: &[&str] = &[
    "SessionStart", "SessionEnd", "PreToolUse", "PostToolUse",
    "Stop", "PreCompact", "PostCompact", "CwdChanged", "FileChanged", "Notification",
];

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

fn settings_path() -> Result<PathBuf> { Ok(paths::claude_home()?.join("settings.json")) }
fn manifest_path() -> Result<PathBuf> { Ok(paths::claude_home()?.join("observer-manifest.json")) }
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
    // Heuristic: walk up from current_exe to find sibling `observer-hook`.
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

fn build_hook_entry(event: &str) -> serde_json::Value {
    serde_json::json!({
        "matcher": ".*",
        "hooks": [
            { "type": "command", "command": format!("{MANAGED_HOOK_PREFIX} {event}") }
        ]
    })
}

fn planned_with_hooks(current: &serde_json::Value) -> serde_json::Value {
    let mut next = current.clone();
    if !next.is_object() { next = serde_json::json!({}); }
    let hooks = next.as_object_mut().unwrap()
        .entry("hooks").or_insert_with(|| serde_json::json!({}));
    let hooks_obj = hooks.as_object_mut().expect("hooks must be object");
    for ev in SUPPORTED_EVENTS {
        let arr = hooks_obj.entry(*ev).or_insert_with(|| serde_json::json!([]));
        if let Some(a) = arr.as_array_mut() {
            let entry = build_hook_entry(ev);
            if !a.iter().any(|e| e == &entry) {
                a.push(entry);
            }
        }
    }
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
    // Minimal unified-style "key: <added/changed>" summary, not a real diff.
    let mut out = String::new();
    let a_s = serde_json::to_string_pretty(a).unwrap_or_default();
    let b_s = serde_json::to_string_pretty(b).unwrap_or_default();
    if a_s == b_s { return "(no changes)".into(); }
    out.push_str("--- current\n+++ planned\n");
    for line in b_s.lines() {
        out.push_str("+ ");
        out.push_str(line);
        out.push('\n');
    }
    out
}

pub fn apply() -> Result<InstallReport> {
    let path = settings_path()?;
    let claude = paths::claude_home()?;
    fs::create_dir_all(&claude)?;
    // Backup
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
        // make executable
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = fs::metadata(&dest)?.permissions();
            perm.set_mode(0o755);
            fs::set_permissions(&dest, perm)?;
        }
    }
    // Manifest
    let manifest = serde_json::json!({
        "installed_at": Utc::now().to_rfc3339(),
        "hook_bin": dest,
        "settings_backup": backup,
        "hooks_owned": SUPPORTED_EVENTS,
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
    if !path.exists() { return Ok(UninstallReport { ok: true, removed_hooks: 0 }); }
    let mut current = read_settings(&path)?;
    let mut removed = 0usize;
    if let Some(hooks) = current.get_mut("hooks").and_then(|v| v.as_object_mut()) {
        for (_event, val) in hooks.iter_mut() {
            if let Some(arr) = val.as_array_mut() {
                let before = arr.len();
                arr.retain(|entry| {
                    let cmd = entry
                        .get("hooks")
                        .and_then(|h| h.as_array())
                        .and_then(|a| a.first())
                        .and_then(|h| h.get("command"))
                        .and_then(|c| c.as_str())
                        .unwrap_or("");
                    !cmd.starts_with(MANAGED_HOOK_PREFIX)
                });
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
    // Remove manifest + binary (best effort).
    let _ = fs::remove_file(manifest_path()?);
    let _ = fs::remove_file(hook_bin_target()?);
    Ok(UninstallReport { ok: true, removed_hooks: removed })
}

pub fn dry_run() -> Result<DryRunReport> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let hook = hook_bin_target()?;
    if !hook.exists() {
        return Ok(DryRunReport { ok: false, roundtrip_event_id: 0,
            error: Some(format!("hook binary not found at {}", hook.display())) });
    }
    let probe_session = format!("_dryrun_{}", uuid_like());
    let payload = serde_json::json!({
        "session_id": probe_session,
        "timestamp": Utc::now().to_rfc3339(),
    });
    let mut child = Command::new(&hook)
        .arg("PostToolUse")
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
        .spawn()?;
    child.stdin.as_mut().unwrap().write_all(payload.to_string().as_bytes())?;
    let status = child.wait()?;
    if !status.success() {
        return Ok(DryRunReport { ok: false, roundtrip_event_id: 0,
            error: Some(format!("hook exited {status:?}")) });
    }
    // Verify in DB.
    let conn = observer_core::db::open_default()?;
    let id: Option<i64> = conn.query_row(
        "SELECT id FROM raw_events WHERE session_id = ?1 ORDER BY id DESC LIMIT 1",
        rusqlite::params![probe_session],
        |r| r.get(0)
    ).ok();
    if let Some(id) = id {
        // Clean up the probe row.
        let _ = conn.execute("DELETE FROM raw_events WHERE id = ?1", rusqlite::params![id]);
        Ok(DryRunReport { ok: true, roundtrip_event_id: id, error: None })
    } else {
        Ok(DryRunReport { ok: false, roundtrip_event_id: 0,
            error: Some("hook ran but no row appeared in raw_events".into()) })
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

    fn isolate_home() -> tempfile::TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("HOME", tmp.path());
        // Hook bin dest inside the temp HOME's .claude/bin
        std::env::remove_var("OBSERVER_HOOK_BIN_DEST");
        tmp
    }

    #[test]
    fn preview_with_no_existing_settings_returns_planned_diff() {
        let _tmp = isolate_home();
        let p = preview().unwrap();
        assert!(!p.planned_diff.contains("(no changes)"));
        assert!(p.planned_diff.contains("PostToolUse"));
    }

    #[test]
    fn apply_then_uninstall_restores_no_managed_hooks() {
        let tmp = isolate_home();
        // Fake hook binary to copy.
        let fake_src = tmp.path().join("fake-hook");
        std::fs::write(&fake_src, "#!/bin/sh\nexit 0\n").unwrap();
        let mut perm = std::fs::metadata(&fake_src).unwrap().permissions();
        perm.set_mode(0o755);
        std::fs::set_permissions(&fake_src, perm).unwrap();
        std::env::set_var("OBSERVER_HOOK_BIN_SRC", &fake_src);

        let r = apply().unwrap();
        assert!(r.ok);
        let settings = std::fs::read_to_string(tmp.path().join(".claude/settings.json")).unwrap();
        assert!(settings.contains("observer-hook PostToolUse"));

        let u = uninstall().unwrap();
        assert!(u.ok);
        assert!(u.removed_hooks >= 10);
        let after = std::fs::read_to_string(tmp.path().join(".claude/settings.json")).unwrap();
        assert!(!after.contains("observer-hook"));
    }
}
```

- [ ] **Step 2: Verify**

Run: `cargo test -p observer-app`
Expected: 2 install tests pass.

- [ ] **Step 3: Commit**

```bash
git add crates/observer-app/src/install.rs
git commit -m "feat(app): hook install/uninstall/preview/dry-run with manifest + backup"
```

---

## Task 5: Realtime watcher (FSEvents on WAL + 2s polling)

**Files:**
- Modify: `crates/observer-app/src/commands/realtime.rs`

- [ ] **Step 1: Write realtime watcher**

```rust
use anyhow::Result;
use notify::{EventKind, RecursiveMode, Watcher};
use observer_core::{db, paths};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const POLL_INTERVAL: Duration = Duration::from_secs(2);

pub fn spawn(app: AppHandle) {
    let last_emitted = Arc::new(AtomicI64::new(0));

    // FSEvents watcher on observer.db-wal.
    let app_fs = app.clone();
    let last_fs = last_emitted.clone();
    std::thread::spawn(move || {
        if let Err(e) = run_fs_watcher(app_fs, last_fs) {
            eprintln!("fs watcher failed: {e:#}");
        }
    });

    // Polling fallback / cooperative ticker.
    let app_poll = app.clone();
    let last_poll = last_emitted;
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL_INTERVAL);
        let _ = check_and_emit(&app_poll, &last_poll);
    });
}

fn run_fs_watcher(app: AppHandle, last_emitted: Arc<AtomicI64>) -> Result<()> {
    let db_path = paths::db_path()?;
    let wal_path = {
        let mut s = db_path.clone().into_os_string();
        s.push("-wal");
        std::path::PathBuf::from(s)
    };
    // Ensure file exists so notify can watch it.
    db::open_default().ok();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            let _ = tx.send(ev);
        }
    })?;
    // Watch the WAL file (or parent dir if WAL doesn't yet exist).
    let target = if wal_path.exists() { wal_path.clone() } else { db_path.parent().unwrap().to_path_buf() };
    watcher.watch(&target, RecursiveMode::NonRecursive)?;
    for ev in rx {
        if matches!(ev.kind, EventKind::Modify(_) | EventKind::Create(_)) {
            let _ = check_and_emit(&app, &last_emitted);
        }
    }
    Ok(())
}

fn check_and_emit(app: &AppHandle, last_emitted: &Arc<AtomicI64>) -> Result<()> {
    let conn = db::open_default()?;
    let current: i64 = conn
        .query_row(
            "SELECT last_event_id FROM ingest_signal WHERE id=1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let prev = last_emitted.load(Ordering::Acquire);
    if current > prev {
        last_emitted.store(current, Ordering::Release);
        // Materialize whatever is new so the UI sees up-to-date rows.
        let mut conn2 = db::open_default()?;
        let _ = observer_ingest::materialize::materialize_all(&mut conn2);
        let _ = app.emit("ingest:new", serde_json::json!({ "last_event_id": current }));
    }
    Ok(())
}
```

- [ ] **Step 2: Verify build**

Run: `cargo build -p observer-app`
Expected: clean.

- [ ] **Step 3: Commit**

```bash
git add crates/observer-app/src/commands/realtime.rs
git commit -m "feat(app): FSEvents WAL watcher + 2s polling for quasi-realtime refresh"
```

---

## Task 6: Frontend — page routing + minimal UI

**Files:**
- Modify: `src/App.tsx`
- Create: `src/lib/tauri.ts`
- Create: `src/lib/hooks.ts`
- Create: `src/pages/Welcome.tsx`
- Create: `src/pages/Transparency.tsx`
- Create: `src/pages/DashboardPlaceholder.tsx`
- Create: `src/components/Card.tsx`

- [ ] **Step 1: Write `src/lib/tauri.ts`**

```ts
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Summary = {
  today_cost_usd: number;
  month_cost_usd: number;
  total_cost_usd: number;
  total_sessions: number;
  total_projects: number;
  today_tokens: number;
  month_tokens: number;
};

export type SessionRow = {
  session_id: string;
  project_path: string | null;
  started_at: string;
  model: string | null;
  cost_usd: number;
  tool_call_count: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
};

export type AuditRow = {
  ts: string;
  actor: string;
  action: string;
  ok: boolean;
  error_msg: string | null;
  detail: string | null;
};

export const api = {
  getSummary: () => invoke<Summary>("get_summary"),
  listRecentSessions: (limit?: number) =>
    invoke<SessionRow[]>("list_recent_sessions", { limit }),
  getTransparencyLog: (limit?: number) =>
    invoke<AuditRow[]>("get_transparency_log", { limit }),
  hookInstallPreview: () => invoke<unknown>("hook_install_preview"),
  hookInstallApply: () => invoke<unknown>("hook_install_apply"),
  hookUninstall: () => invoke<unknown>("hook_uninstall"),
  dryRunCheck: () => invoke<unknown>("dry_run_check"),
};

export const onIngestNew = (cb: () => void) =>
  listen<{ last_event_id: number }>("ingest:new", () => cb());
```

- [ ] **Step 2: Write `src/lib/hooks.ts`**

```ts
import { useEffect } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api, onIngestNew } from "./tauri";

export function useLiveRefresh() {
  const qc = useQueryClient();
  useEffect(() => {
    const unlisten = onIngestNew(() => qc.invalidateQueries());
    return () => { void unlisten.then((u) => u()); };
  }, [qc]);
}

export const useSummary = () =>
  useQuery({ queryKey: ["summary"], queryFn: api.getSummary });

export const useSessions = (limit = 20) =>
  useQuery({ queryKey: ["sessions", limit], queryFn: () => api.listRecentSessions(limit) });

export const useTransparency = (limit = 100) =>
  useQuery({ queryKey: ["audit", limit], queryFn: () => api.getTransparencyLog(limit) });
```

- [ ] **Step 3: Write `src/components/Card.tsx`**

```tsx
import { ReactNode } from "react";

export function Card({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="rounded-lg border border-border bg-background p-4">
      <h2 className="text-sm font-medium text-muted-foreground mb-2">{title}</h2>
      {children}
    </section>
  );
}
```

- [ ] **Step 4: Write `src/pages/Welcome.tsx`**

```tsx
import { useState } from "react";
import { api } from "@/lib/tauri";

type Phase = "intro" | "preview" | "applied" | "verified" | "error";

export default function Welcome({ onDone }: { onDone: () => void }) {
  const [phase, setPhase] = useState<Phase>("intro");
  const [diff, setDiff] = useState<string>("");
  const [err, setErr] = useState<string>("");

  async function loadPreview() {
    try {
      const p: any = await api.hookInstallPreview();
      setDiff(p.planned_diff);
      setPhase("preview");
    } catch (e) { setErr(`${e}`); setPhase("error"); }
  }
  async function applyInstall() {
    try {
      await api.hookInstallApply();
      setPhase("applied");
      const dr: any = await api.dryRunCheck();
      setPhase(dr.ok ? "verified" : "error");
      if (!dr.ok) setErr(dr.error || "dry-run failed");
    } catch (e) { setErr(`${e}`); setPhase("error"); }
  }

  return (
    <div className="max-w-3xl mx-auto p-8 space-y-6">
      <h1 className="text-3xl font-semibold">Welcome to Vibe Observer</h1>
      <p className="text-muted-foreground">
        Observer captures Claude Code hook events into a local SQLite database so you can see
        where every token goes. All data stays on your machine.
      </p>

      {phase === "intro" && (
        <button className="px-4 py-2 rounded bg-primary text-primary-foreground"
                onClick={loadPreview}>
          Show me what will change
        </button>
      )}

      {phase === "preview" && (
        <>
          <pre className="text-xs bg-muted p-3 rounded max-h-64 overflow-auto">{diff}</pre>
          <div className="flex gap-2">
            <button className="px-4 py-2 rounded bg-primary text-primary-foreground"
                    onClick={applyInstall}>
              Enable Observer
            </button>
            <button className="px-4 py-2 rounded border" onClick={() => setPhase("intro")}>
              Back
            </button>
          </div>
        </>
      )}

      {phase === "applied" && <p>Installing… running dry-run probe…</p>}

      {phase === "verified" && (
        <>
          <p className="text-green-600">✓ Hooks installed and verified.</p>
          <button className="px-4 py-2 rounded bg-primary text-primary-foreground"
                  onClick={onDone}>
            Go to Dashboard
          </button>
        </>
      )}

      {phase === "error" && (
        <p className="text-destructive">Error: {err}</p>
      )}
    </div>
  );
}
```

- [ ] **Step 5: Write `src/pages/Transparency.tsx`**

```tsx
import { useTransparency } from "@/lib/hooks";
import { api } from "@/lib/tauri";
import { Card } from "@/components/Card";

export default function Transparency() {
  const audit = useTransparency(200);
  return (
    <div className="p-8 space-y-4">
      <h1 className="text-2xl font-semibold">Transparency</h1>
      <Card title="Actions">
        <div className="flex gap-2">
          <button className="px-3 py-1 rounded border"
                  onClick={() => api.dryRunCheck().then((r) => alert(JSON.stringify(r)))}>
            Run dry-run probe
          </button>
          <button className="px-3 py-1 rounded border"
                  onClick={() => confirm("Uninstall Observer hooks?") && api.hookUninstall()}>
            Uninstall hooks
          </button>
        </div>
      </Card>
      <Card title={`Audit log (${audit.data?.length ?? 0})`}>
        <div className="max-h-[500px] overflow-auto text-xs font-mono">
          {audit.data?.map((row, i) => (
            <div key={i} className={row.ok ? "" : "text-destructive"}>
              {row.ts}  {row.ok ? "OK " : "ERR"}  {row.actor.padEnd(10)} {row.action}
              {row.error_msg ? `  — ${row.error_msg}` : ""}
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
```

- [ ] **Step 6: Write `src/pages/DashboardPlaceholder.tsx`**

```tsx
import { useSummary, useSessions } from "@/lib/hooks";
import { Card } from "@/components/Card";

export default function DashboardPlaceholder() {
  const s = useSummary();
  const sessions = useSessions(10);

  return (
    <div className="p-8 space-y-4">
      <h1 className="text-2xl font-semibold">Dashboard <span className="text-muted-foreground text-base font-normal">(placeholder — full UI in Plan 3)</span></h1>
      <div className="grid grid-cols-3 gap-3">
        <Card title="Today">${s.data?.today_cost_usd.toFixed(2) ?? "—"}</Card>
        <Card title="Month">${s.data?.month_cost_usd.toFixed(2) ?? "—"}</Card>
        <Card title="Total">${s.data?.total_cost_usd.toFixed(2) ?? "—"} · {s.data?.total_sessions ?? 0} sessions · {s.data?.total_projects ?? 0} projects</Card>
      </div>
      <Card title="Recent sessions">
        <table className="text-xs w-full">
          <thead className="text-muted-foreground">
            <tr><th className="text-left">session</th><th className="text-left">project</th><th className="text-left">model</th><th className="text-right">cost</th><th className="text-right">tools</th></tr>
          </thead>
          <tbody>
          {sessions.data?.map((r) => (
            <tr key={r.session_id} className="border-t border-border">
              <td className="truncate max-w-[160px]">{r.session_id}</td>
              <td className="truncate max-w-[240px]">{r.project_path ?? "-"}</td>
              <td>{r.model ?? "-"}</td>
              <td className="text-right">${r.cost_usd.toFixed(4)}</td>
              <td className="text-right">{r.tool_call_count}</td>
            </tr>
          ))}
          </tbody>
        </table>
      </Card>
    </div>
  );
}
```

- [ ] **Step 7: Write `src/App.tsx`**

```tsx
import { useState } from "react";
import { useLiveRefresh } from "@/lib/hooks";
import Welcome from "@/pages/Welcome";
import Transparency from "@/pages/Transparency";
import DashboardPlaceholder from "@/pages/DashboardPlaceholder";

type Tab = "welcome" | "dashboard" | "transparency";

export default function App() {
  useLiveRefresh();
  const [tab, setTab] = useState<Tab>("dashboard");
  return (
    <div className="min-h-full">
      <nav className="flex gap-1 border-b border-border px-4 py-2 text-sm">
        {(["welcome", "dashboard", "transparency"] as const).map((t) => (
          <button key={t}
            onClick={() => setTab(t)}
            className={`px-3 py-1 rounded ${tab === t ? "bg-muted" : ""}`}>
            {t}
          </button>
        ))}
      </nav>
      {tab === "welcome" && <Welcome onDone={() => setTab("dashboard")} />}
      {tab === "dashboard" && <DashboardPlaceholder />}
      {tab === "transparency" && <Transparency />}
    </div>
  );
}
```

- [ ] **Step 8: Build the frontend**

Run: `pnpm build`
Expected: success.

- [ ] **Step 9: Commit**

```bash
git add src/
git commit -m "feat(ui): three-page app shell (welcome/dashboard placeholder/transparency)"
```

---

## Task 7: Launch & smoke

- [ ] **Step 1: `cargo tauri dev`** in one terminal — verify app window opens, dashboard placeholder shows real numbers from the SQLite DB created by Plan 1.

- [ ] **Step 2: Click "Welcome → Show me what will change"** — verify diff renders.

- [ ] **Step 3: (Optional) Apply, then go to Transparency** — verify uninstall removes hooks cleanly and `settings.json` returns to original shape.

- [ ] **Step 4: Final commit + tag**

```bash
git tag plan-2-app-shell
```

---

# Plan 2 Verification Checklist

- `cargo build --workspace` clean
- `cargo test --workspace` all green (Plan 1's 28 + install module tests)
- `pnpm build` produces `dist/`
- `cargo tauri dev` launches a window
- Dashboard placeholder shows non-zero numbers (assuming Plan 1 backfill has been run)
- Welcome → preview → apply → dry-run round-trip works
- Transparency uninstall removes our entries from settings.json byte-for-byte clean (other tools' hooks preserved)
- Realtime refresh fires when a new event is appended to raw_events (manual test: invoke observer-hook directly while app is open, see Dashboard numbers tick)
