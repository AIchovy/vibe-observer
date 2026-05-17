# Claude Code Observer — Phase 1 Plan 3: Dashboard UI + Packaging

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** Replace the `DashboardPlaceholder` with the four real Dashboard sections (Cost Attribution / Token Detail / Behavior Analysis / Transparency [already done in Plan 2]), add a Session detail drill-down, and build a macOS `.app` bundle.

**Architecture:** New backend Tauri commands return pre-aggregated query results so the frontend can render charts directly. The frontend uses `recharts` for line + bar + pie + heatmap-style components. Section structure follows design §8: cost-attribution has 4 sub-views (project / session / model / tool); token-detail has cache rate + top-10 + stacked breakdown; behavior has tool-frequency heatmap + file-access + loop detection.

**Tech Stack:** Same as Plan 2, plus `recharts` 2.x for charts.

---

## Task 1: Backend Dashboard query commands

**Files:**
- Modify: `crates/observer-app/src/commands/queries.rs`
- Modify: `crates/observer-app/src/commands/mod.rs`
- Modify: `crates/observer-app/src/lib.rs` (handler registration)

- [ ] **Step 1: Add query functions to queries.rs**

Append the following functions (full code listed in implementation):

- `cost_by_project_impl(days: i64) -> Vec<ProjectCost>` — `SELECT project_path, SUM(cost_usd), SUM(input+output+cache_read), COUNT(*) FROM sessions WHERE started_at >= date('now', '-N days') GROUP BY project_path ORDER BY 2 DESC LIMIT 50`
- `cost_by_model_impl(days)` — same but `GROUP BY model`
- `cost_by_tool_impl(days)` — joins `tool_calls` to `sessions`, groups by tool_name; cost attributed proportionally (count-based, since per-tool cost isn't directly tracked: `tool_cost = session.cost * (tool_calls_in_session / total_tool_calls_in_session)`)
- `daily_cost_trend_impl(days)` — `SELECT date(started_at), SUM(cost_usd), SUM(input+output+cache_read) GROUP BY date(...)`
- `cache_hit_rate_impl()` — overall: `SUM(cache_read) / SUM(input + cache_read)` from sessions
- `top_sessions_impl(limit, by_field)` — `ORDER BY cost_usd DESC` or `tool_call_count DESC`
- `tool_frequency_heatmap_impl(days)` — `SELECT tool_name, strftime('%w', started_at), strftime('%H', started_at), COUNT(*) GROUP BY 1,2,3` (returns rows; frontend pivots)
- `file_access_frequency_impl(days, limit)` — extracts file paths from `tool_calls.input_summary` (only when `tool_name IN ('Read','Edit','Write')`); returns `(path, access_count, sessions_seen)`
- `loop_warnings_impl(days)` — query `tool_calls` for same-file-3+-times-in-session AND same-command-failed-2+-times-in-session
- `session_detail_impl(session_id)` — full session including ordered tool_calls list

- [ ] **Step 2: Register every new command in `commands/mod.rs` and `lib.rs`**

- [ ] **Step 3: Tests** — add a single integration test that seeds 2 sessions across 2 projects + a few tool_calls, then verifies each of the new query functions returns expected aggregates.

- [ ] **Step 4: Commit** — `git commit -m "feat(app): backend queries for Dashboard 4 sections"`

---

## Task 2: Recharts integration + chart primitives

**Files:**
- Modify: `package.json` (add `recharts`)
- Create: `src/components/charts/PieBreakdown.tsx`
- Create: `src/components/charts/LineTrend.tsx`
- Create: `src/components/charts/StackedBars.tsx`
- Create: `src/components/charts/Heatmap.tsx`
- Create: `src/components/Tabs.tsx`

- [ ] **Step 1:** `pnpm add recharts`

- [ ] **Step 2: Implement four small chart wrappers** — pure-presentational components taking typed `data` props. Heatmap is built with Tailwind grid (24×7), color via `bg-[hsl(var(--primary)/N%)]`.

- [ ] **Step 3: Tabs component** — minimal accessible Radix-less tabs (just buttons + state).

- [ ] **Step 4:** `pnpm build` — verify no TS errors.

- [ ] **Step 5:** Commit — `git commit -m "feat(ui): chart primitives (line/bar/pie/heatmap) and tabs"`

---

## Task 3: Cost Attribution section

**Files:**
- Create: `src/pages/sections/CostAttribution.tsx`
- Modify: `src/lib/tauri.ts` (typed API for new queries)
- Modify: `src/lib/hooks.ts` (`useCostByProject`, `useCostByModel`, etc.)

- [ ] **Step 1:** Add TS types for backend query DTOs.

- [ ] **Step 2:** Build `CostAttribution.tsx` with:
  - Tabs: By project / By session / By model / By tool
  - Trend line at top showing 30-day daily cost
  - For each tab, a horizontal bar chart or a sortable table (top 10)

- [ ] **Step 3:** `pnpm build`

- [ ] **Step 4:** Commit — `git commit -m "feat(ui): cost attribution section"`

---

## Task 4: Token Detail section

**Files:**
- Create: `src/pages/sections/TokenDetail.tsx`

- [ ] **Step 1:** Build with three subcomponents:
  - Top-line: Cache hit rate (big number) + monthly tokens grouped by input/output/cache_read/cache_write
  - Stacked bars of token use over time (last 30 days)
  - Top-10 most expensive sessions table — click to open session detail (Task 6)

- [ ] **Step 2:** `pnpm build`

- [ ] **Step 3:** Commit — `git commit -m "feat(ui): token detail section"`

---

## Task 5: Behavior Analysis section

**Files:**
- Create: `src/pages/sections/BehaviorAnalysis.tsx`

- [ ] **Step 1:** Build with three subcomponents:
  - Tool-frequency heatmap (24 hours × 7 days, color = count)
  - File-access frequency table (top 20)
  - Loop warnings list — "file X read N times in session Y", "command Z failed N times in session Y"

- [ ] **Step 2:** `pnpm build`

- [ ] **Step 3:** Commit — `git commit -m "feat(ui): behavior analysis section"`

---

## Task 6: Session detail page

**Files:**
- Create: `src/pages/SessionDetail.tsx`

- [ ] **Step 1:** Takes `session_id` route-state. Shows:
  - Header: session_id, project, started_at, model, total cost, token breakdown
  - Linear timeline of tool_calls with seq, tool_name, started_at, success badge, input_summary (truncated; expandable on click)
  - "Back to list" button

- [ ] **Step 2:** Wire up navigation from Top-10 sessions table and Recent sessions table.

- [ ] **Step 3:** `pnpm build`

- [ ] **Step 4:** Commit — `git commit -m "feat(ui): session detail page with timeline"`

---

## Task 7: Top-level Dashboard wrapper + replace placeholder

**Files:**
- Modify: `src/App.tsx`
- Create: `src/pages/Dashboard.tsx`
- Delete: `src/pages/DashboardPlaceholder.tsx`

- [ ] **Step 1:** `Dashboard.tsx` renders the Today header card (existing) + tab-pivot for the four sections. Sticky tab bar at the top.

- [ ] **Step 2:** Wire up routing so a click on a session in Dashboard navigates to `SessionDetail` (use simple route-state pattern: `useState` for `current_route`).

- [ ] **Step 3:** `pnpm build` — verify whole app compiles.

- [ ] **Step 4:** Commit — `git commit -m "feat(ui): Dashboard wrapper replaces placeholder"`

---

## Task 8: macOS packaging (cargo tauri build)

**Files:**
- Modify: `crates/observer-app/tauri.conf.json` (icon assets, bundle config)
- Create: `crates/observer-app/icons/icon.icns` (proper macOS icon set)

- [ ] **Step 1:** Generate macOS-native iconset from PNG using `iconutil` (only requires the existing `icon.png`).

```bash
mkdir -p crates/observer-app/icons/icon.iconset
sips -z 16 16     crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_16x16.png
sips -z 32 32     crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_16x16@2x.png
sips -z 32 32     crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_32x32.png
sips -z 64 64     crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_32x32@2x.png
sips -z 128 128   crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_128x128.png
sips -z 256 256   crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_128x128@2x.png
sips -z 256 256   crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_256x256.png
sips -z 512 512   crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_256x256@2x.png
sips -z 512 512   crates/observer-app/icons/icon.png --out crates/observer-app/icons/icon.iconset/icon_512x512.png
cp                crates/observer-app/icons/icon.png            crates/observer-app/icons/icon.iconset/icon_512x512@2x.png
iconutil -c icns  crates/observer-app/icons/icon.iconset -o crates/observer-app/icons/icon.icns
```

- [ ] **Step 2:** Add `icon.icns` to `tauri.conf.json` bundle.icon array.

- [ ] **Step 3:** Build:

```bash
cargo tauri build --no-bundle 2>&1 | tail -5
```

(`--no-bundle` builds the release binary without DMG/code-signing, which would require Apple Developer ID — we'll set those up later.)

- [ ] **Step 4:** Verify `target/release/observer-app` exists and runs:

```bash
ls -la target/release/observer-app
./target/release/observer-app &
sleep 2
pkill observer-app
```

- [ ] **Step 5:** Commit — `git commit -m "build: macOS icons + tauri build verification"`

---

## Plan 3 Verification Checklist

- All 4 Dashboard sections render real data from the Plan 1 SQLite DB
- Top-10 session click navigates to Session detail
- Cost trend chart shows last 30 days
- Heatmap shows tool-call activity over week-by-hour
- `cargo tauri build --no-bundle` produces a working binary
- `cargo ci-test` passes (Plan 2's 31 + any new tests in Task 1)
- `cargo ci-lint` clean, `pnpm build` clean
