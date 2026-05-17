import { useEffect } from "react";
import { useQueryClient } from "@tanstack/react-query";
import {
  useEfficiencySessions,
  useLoopWarnings,
  useObserverStatus,
  useSummary,
  useUserSettings,
} from "@/lib/hooks";
import { onIngestNew } from "@/lib/tauri";
import { basename, splitProject } from "@/lib/projectPath";

function fmt$(v: number): string {
  // Match Dashboard: always 2 decimals for values ≥ 1¢ so the popover and
  // the big card never disagree by a rounding cent (e.g. $1640.52 vs $1641).
  if (v >= 0.01) return `$${v.toFixed(2)}`;
  return `$${v.toFixed(4)}`;
}

function relativeTime(iso: string | null | undefined): string {
  if (!iso) return "—";
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "—";
  const diff = (Date.now() - t) / 1000;
  if (diff < 60) return `${diff.toFixed(0)}s`;
  if (diff < 3600) return `${(diff / 60).toFixed(0)}m`;
  return `${(diff / 3600).toFixed(1)}h`;
}

export default function Popover() {
  const summary = useSummary();
  const settings = useUserSettings();
  const status = useObserverStatus();
  const efficiency = useEfficiencySessions(7, 1.0, 3);
  const warns = useLoopWarnings(7);
  const qc = useQueryClient();

  // Live refresh: invalidate everything whenever a new event lands.
  useEffect(() => {
    const unsub = onIngestNew(() => qc.invalidateQueries());
    return () => {
      void unsub.then((u) => u());
    };
  }, [qc]);

  const isSubscription = settings.data?.effective_mode === "subscription";
  const monthlyFee = settings.data?.subscription_monthly_usd ?? 200;
  const monthValue = summary.data?.month_cost_usd ?? 0;
  const roi = monthlyFee > 0 ? monthValue / monthlyFee : 0;

  // Health summary: count installed hooks vs those that have fired today.
  const recentlyFiredHooks =
    status.data?.hooks.filter((h) => {
      if (!h.installed || !h.last_fired_ts) return false;
      return Date.now() - Date.parse(h.last_fired_ts) < 3600 * 1000;
    }).length ?? 0;
  const installedHooks =
    status.data?.hooks.filter((h) => h.installed).length ?? 0;

  return (
    <div className="h-full flex flex-col bg-background text-foreground p-3 gap-3 text-xs">
      <header className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <div className="w-2 h-2 rounded-full bg-green-500" />
          <span className="font-semibold">Vibe Observer</span>
        </div>
        <button
          className="text-[10px] text-muted-foreground hover:text-foreground"
          onClick={async () => {
            // open the main dashboard window via Tauri command surface
            const { WebviewWindow } = await import(
              "@tauri-apps/api/webviewWindow"
            );
            const main = await WebviewWindow.getByLabel("main");
            if (main) {
              await main.show();
              await main.setFocus();
            }
          }}
        >
          Open Dashboard ↗
        </button>
      </header>

      {/* Today / Month big numbers */}
      <div className="grid grid-cols-2 gap-2">
        <div className="rounded border border-border p-2">
          <div className="text-[10px] text-muted-foreground">today</div>
          <div className="text-xl font-semibold tabular-nums">
            {fmt$(summary.data?.today_cost_usd ?? 0)}
          </div>
          {isSubscription && (
            <div className="text-[9px] text-muted-foreground">
              API-equivalent
            </div>
          )}
        </div>
        <div className="rounded border border-border p-2">
          <div className="text-[10px] text-muted-foreground">month</div>
          <div className="text-xl font-semibold tabular-nums">
            {fmt$(monthValue)}
          </div>
          {isSubscription && (
            <div
              className={`text-[9px] ${roi >= 1 ? "text-green-700 dark:text-green-300" : "text-amber-700 dark:text-amber-300"}`}
            >
              {roi >= 1
                ? `${roi.toFixed(1)}× ROI vs $${monthlyFee.toFixed(0)}/mo`
                : `${(roi * 100).toFixed(0)}% utilised`}
            </div>
          )}
        </div>
      </div>

      {/* Hook health */}
      <div className="rounded border border-border p-2">
        <div className="flex items-center justify-between">
          <div>
            <div className="text-[10px] text-muted-foreground">hooks</div>
            <div className="tabular-nums">
              <span className="font-semibold">
                {recentlyFiredHooks} / {installedHooks}
              </span>
              <span className="text-muted-foreground"> active (1h)</span>
            </div>
          </div>
          <div className="text-right">
            <div className="text-[10px] text-muted-foreground">DB</div>
            <div className="tabular-nums">
              {((status.data?.db_bytes ?? 0) / 1e6).toFixed(0)} MB ·{" "}
              {status.data?.sessions_total ?? 0} sessions
            </div>
          </div>
        </div>
      </div>

      {/* This-week priciest sessions */}
      <div className="rounded border border-border p-2 flex-1 overflow-hidden flex flex-col">
        <div className="text-[10px] text-muted-foreground mb-1">
          priciest sessions this week
        </div>
        <div className="overflow-y-auto flex-1 space-y-1">
          {(efficiency.data ?? []).slice(0, 3).map((r) => {
            const { root, worktree } = splitProject(r.project_path);
            const projLabel =
              root === "-" ? "(unknown project)" : basename(root);
            // title shown on hover: full path + session id + start time
            const hover = [
              `project: ${r.project_path ?? "(unknown)"}`,
              `session: ${r.session_id}`,
              `started: ${r.started_at.replace("T", " ").slice(0, 19)}`,
              `${r.tool_call_count} tool calls`,
            ].join("\n");
            return (
              <div
                key={r.session_id}
                className="flex items-center gap-2 py-0.5"
                title={hover}
              >
                <div className="flex-1 min-w-0">
                  <div className="truncate">{projLabel}</div>
                  {worktree && (
                    <div className="text-[9px] text-muted-foreground truncate">
                      → {worktree}
                    </div>
                  )}
                </div>
                <div className="text-right">
                  <div className="tabular-nums font-semibold">
                    {fmt$(r.cost_usd)}
                  </div>
                  <div className="text-[9px] text-muted-foreground tabular-nums">
                    {fmt$(r.cost_per_tool)}/tool
                  </div>
                </div>
              </div>
            );
          })}
          {(efficiency.data ?? []).length === 0 && (
            <div className="text-[10px] text-muted-foreground py-1">
              no qualifying sessions
            </div>
          )}
        </div>
      </div>

      {/* Loop / cluster warnings */}
      {(warns.data ?? []).length > 0 && (
        <div className="rounded border border-amber-500/40 bg-amber-500/5 p-2">
          <div className="text-[10px] text-amber-700 dark:text-amber-300">
            ⚠ {warns.data?.length} loop / failure cluster
            {(warns.data?.length ?? 0) > 1 ? "s" : ""} this week
          </div>
          <div className="text-[9px] text-muted-foreground mt-0.5">
            top: {warns.data?.[0]?.kind} · {warns.data?.[0]?.detail.slice(0, 50)}
          </div>
        </div>
      )}

      <footer className="text-[9px] text-muted-foreground text-center">
        updated {relativeTime(summary.dataUpdatedAt ? new Date(summary.dataUpdatedAt).toISOString() : null)} ago · click outside to dismiss
      </footer>
    </div>
  );
}
