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

export type InstallPreview = {
  current_settings: unknown;
  planned_diff: string;
  claude_home_exists: boolean;
};

export type DryRunReport = {
  ok: boolean;
  roundtrip_event_id: number;
  error: string | null;
};

export type BreakdownRow = {
  key: string;
  cost_usd: number;
  tokens: number;
  count: number;
  /** Number of distinct sub-paths (worktrees) under this project root.
   *  Only present on cost_by_project rows; > 1 means the UI should
   *  offer a click-to-expand control. */
  children_count?: number;
};

export type DailyPoint = {
  day: string;
  cost_usd: number;
  input_tokens: number;
  output_tokens: number;
  cache_read_tokens: number;
  cache_write_tokens: number;
};

export type CacheStats = {
  overall_hit_rate: number;
  total_input_tokens: number;
  total_cache_read_tokens: number;
  total_output_tokens: number;
  total_cache_write_tokens: number;
};

export type HeatmapCell = {
  day_of_week: number;
  hour: number;
  count: number;
};

export type FileAccessRow = {
  path: string;
  access_count: number;
  sessions_seen: number;
};

export type LoopWarning = {
  kind: "repeated_read" | "failure_cluster";
  session_id: string;
  detail: string;
  count: number;
};

export type ToolCallDetail = {
  seq: number;
  tool_name: string;
  started_at: string;
  duration_ms: number | null;
  success: number | null;
  input_summary: string | null;
};

export type SessionDetail = {
  session: SessionRow;
  tool_calls: ToolCallDetail[];
};

export type EfficiencyRow = {
  session_id: string;
  project_path: string | null;
  started_at: string;
  cost_usd: number;
  tool_call_count: number;
  success_rate: number | null;
  failures: number;
  compact_count: number;
  cost_per_tool: number;
};

export type FileSessionUse = {
  session_id: string;
  project_path: string | null;
  started_at: string;
  access_count: number;
};

export type UserSettings = {
  user_mode: "auto" | "api_key" | "subscription";
  subscription_plan:
    | "free_pro"
    | "max5x"
    | "max20x"
    | "team"
    | "enterprise"
    | "custom";
  subscription_monthly_usd: number;
  has_api_key_in_keychain: boolean;
  effective_mode: "api_key" | "subscription";
};

export type HookHealthRow = {
  event_type: string;
  installed: boolean;
  is_async: boolean;
  total_events: number;
  last_fired_ts: string | null;
};

export type ObserverStatus = {
  hooks: HookHealthRow[];
  hook_binary_path: string;
  settings_path: string;
  settings_managed: boolean;
  db_path: string;
  db_bytes: number;
  raw_events_total: number;
  sessions_total: number;
  last_significant_action_ts: string | null;
};

export type SessionSpan = {
  idx: number;
  kind: "user" | "assistant" | "tool" | "compact" | "session_start";
  label: string;
  start_sec: number;
  duration_sec: number;
  start_ts: string;
  success: boolean | null;
  timeline_idx: number | null;
};

export type TimelineItem = {
  idx: number;
  ts: string;
  kind:
    | "user_prompt"
    | "assistant_text"
    | "tool_use"
    | "tool_result"
    | "compact"
    | "session_start";
  text: string | null;
  truncated: boolean;
  tool_name: string | null;
  tool_use_id: string | null;
  tool_input: string | null;
  success: number | null;
  duration_ms: number | null;
  is_error: boolean | null;
  model: string | null;
  cost_usd: number | null;
};

export const api = {
  getSummary: () => invoke<Summary>("get_summary"),
  listRecentSessions: (limit?: number) =>
    invoke<SessionRow[]>("list_recent_sessions", { limit }),
  getTransparencyLog: (limit?: number) =>
    invoke<AuditRow[]>("get_transparency_log", { limit }),
  observerStatus: () => invoke<ObserverStatus>("observer_status"),
  purgeNoisyAudit: () => invoke<number>("purge_noisy_audit"),
  getUserSettings: () => invoke<UserSettings>("get_user_settings"),
  setUserSettings: (s: UserSettings) =>
    invoke<UserSettings>("set_user_settings", { settings: s }),
  costByProject: (days?: number) =>
    invoke<BreakdownRow[]>("cost_by_project", { days }),
  projectWorktrees: (root: string, days?: number) =>
    invoke<BreakdownRow[]>("project_worktrees", { root, days }),
  costByModel: (days?: number) =>
    invoke<BreakdownRow[]>("cost_by_model", { days }),
  costByTool: (days?: number) =>
    invoke<BreakdownRow[]>("cost_by_tool", { days }),
  dailyCostTrend: (days?: number) =>
    invoke<DailyPoint[]>("daily_cost_trend", { days }),
  cacheStats: () => invoke<CacheStats>("cache_stats"),
  topSessions: (limit?: number, by?: "cost" | "tools" | "tokens") =>
    invoke<SessionRow[]>("top_sessions", { limit, by }),
  toolHeatmap: (days?: number) =>
    invoke<HeatmapCell[]>("tool_heatmap", { days }),
  topToolsByCalls: (days?: number, limit?: number) =>
    invoke<BreakdownRow[]>("top_tools_by_calls", { days, limit }),
  fileAccess: (days?: number, limit?: number) =>
    invoke<FileAccessRow[]>("file_access", { days, limit }),
  loopWarnings: (days?: number) =>
    invoke<LoopWarning[]>("loop_warnings", { days }),
  sessionDetail: (session_id: string) =>
    invoke<SessionDetail>("session_detail", { sessionId: session_id }),
  sessionTimeline: (session_id: string) =>
    invoke<TimelineItem[]>("session_timeline", { sessionId: session_id }),
  sessionSpans: (session_id: string) =>
    invoke<SessionSpan[]>("session_spans", { sessionId: session_id }),
  efficiencySessions: (days?: number, minCost?: number, limit?: number) =>
    invoke<EfficiencyRow[]>("efficiency_sessions", {
      days,
      minCost: minCost,
      limit,
    }),
  fileSessionUses: (path: string, days?: number) =>
    invoke<FileSessionUse[]>("file_session_uses", { path, days }),
  triggerBackfill: () =>
    invoke<{ triggered: boolean }>("trigger_backfill"),
  hookInstallPreview: () => invoke<InstallPreview>("hook_install_preview"),
  hookInstallApply: () => invoke<unknown>("hook_install_apply"),
  hookUninstall: () => invoke<{ ok: boolean; removed_hooks: number }>("hook_uninstall"),
  dryRunCheck: () => invoke<DryRunReport>("dry_run_check"),
};

export const onIngestNew = (cb: () => void) =>
  listen<{ last_event_id: number }>("ingest:new", () => cb());

export type BackfillEvent =
  | { kind: "start"; files_total: number }
  | { kind: "progress"; files_done: number; files_total: number; events: number }
  | { kind: "done"; files_scanned: number; events_inserted: number }
  | { kind: "error"; error: string };

export function onBackfill(cb: (ev: BackfillEvent) => void) {
  const subs = [
    listen<{ files_total: number }>("backfill:start", (e) =>
      cb({ kind: "start", files_total: e.payload.files_total }),
    ),
    listen<{ files_done: number; files_total: number; events: number }>(
      "backfill:progress",
      (e) => cb({ kind: "progress", ...e.payload }),
    ),
    listen<{ files_scanned: number; events_inserted: number }>(
      "backfill:done",
      (e) => cb({ kind: "done", ...e.payload }),
    ),
    listen<{ error: string }>("backfill:error", (e) =>
      cb({ kind: "error", error: e.payload.error }),
    ),
  ];
  return async () => {
    for (const s of subs) (await s)();
  };
}
