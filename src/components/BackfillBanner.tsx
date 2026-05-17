import { useEffect, useState } from "react";
import { api, onBackfill, BackfillEvent } from "@/lib/tauri";

type State =
  | { kind: "idle" }
  | { kind: "start"; total: number }
  | { kind: "progress"; done: number; total: number; events: number }
  | { kind: "done"; files: number; events: number }
  | { kind: "error"; error: string };

export function BackfillBanner() {
  const [state, setState] = useState<State>({ kind: "idle" });

  useEffect(() => {
    const unsub = onBackfill((e: BackfillEvent) => {
      if (e.kind === "start") setState({ kind: "start", total: e.files_total });
      else if (e.kind === "progress")
        setState({
          kind: "progress",
          done: e.files_done,
          total: e.files_total,
          events: e.events,
        });
      else if (e.kind === "done")
        setState({ kind: "done", files: e.files_scanned, events: e.events_inserted });
      else setState({ kind: "error", error: e.error });
    });
    return () => {
      void unsub();
    };
  }, []);

  // Auto-fade the "done" state after 4s.
  useEffect(() => {
    if (state.kind !== "done") return;
    const t = setTimeout(() => setState({ kind: "idle" }), 4000);
    return () => clearTimeout(t);
  }, [state]);

  if (state.kind === "idle") {
    return (
      <div className="px-4 py-1 text-xs flex items-center gap-2 border-b border-border bg-background">
        <span className="text-muted-foreground">
          Idle — Dashboard reads from your local SQLite. No new scan running.
        </span>
        <button
          className="ml-auto px-2 py-0.5 rounded border text-xs"
          onClick={() => api.triggerBackfill()}
        >
          Re-scan ~/.claude/projects/
        </button>
      </div>
    );
  }
  if (state.kind === "start") {
    return (
      <Banner tone="info">
        Scanning ~/.claude/projects/ — found {state.total} JSONL files…
      </Banner>
    );
  }
  if (state.kind === "progress") {
    const pct = state.total === 0 ? 0 : (state.done / state.total) * 100;
    return (
      <Banner tone="info">
        <div className="flex items-center gap-3 w-full">
          <span>
            Importing {state.done}/{state.total} sessions — {state.events} events
          </span>
          <div className="flex-1 h-1.5 bg-muted rounded overflow-hidden">
            <div
              className="h-1.5 bg-primary transition-all"
              style={{ width: `${pct}%` }}
            />
          </div>
        </div>
      </Banner>
    );
  }
  if (state.kind === "done") {
    return (
      <Banner tone="ok">
        ✓ Import complete — {state.files} files, {state.events} events. Dashboard updated.
      </Banner>
    );
  }
  return (
    <Banner tone="error">
      Backfill error: {state.error}
      <button
        className="ml-auto px-2 py-0.5 rounded border text-xs"
        onClick={() => api.triggerBackfill()}
      >
        Retry
      </button>
    </Banner>
  );
}

function Banner({
  children,
  tone,
}: {
  children: React.ReactNode;
  tone: "info" | "ok" | "error";
}) {
  const bg =
    tone === "ok"
      ? "bg-green-500/10 text-green-700 dark:text-green-300"
      : tone === "error"
        ? "bg-red-500/10 text-red-700 dark:text-red-300"
        : "bg-primary/5";
  return (
    <div
      className={`px-4 py-1.5 text-xs flex items-center gap-2 border-b border-border ${bg}`}
    >
      {children}
    </div>
  );
}
