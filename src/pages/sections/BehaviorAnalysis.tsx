import { useState } from "react";
import { Card } from "@/components/Card";
import { Heatmap } from "@/components/charts/Heatmap";
import {
  useEfficiencySessions,
  useFileAccess,
  useFileSessionUses,
  useLoopWarnings,
  useToolHeatmap,
  useTopToolsByCalls,
} from "@/lib/hooks";
import type { BreakdownRow, EfficiencyRow, FileAccessRow } from "@/lib/tauri";
import { basename, splitProject } from "@/lib/projectPath";

function fmtN(v: number) {
  if (v >= 1e6) return `${(v / 1e6).toFixed(1)}M`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
  return `${v}`;
}

function TopToolsBars({ rows }: { rows: BreakdownRow[] }) {
  const max = Math.max(...rows.map((r) => r.count), 1);
  return (
    <div className="space-y-1.5">
      {rows.map((r) => (
        <div key={r.key} className="flex items-center gap-2 text-xs">
          <span className="w-24 shrink-0 truncate" title={r.key}>
            {r.key}
          </span>
          <div className="flex-1 h-3 bg-muted rounded overflow-hidden">
            <div
              className="h-3 bg-primary"
              style={{ width: `${(r.count / max) * 100}%` }}
            />
          </div>
          <span className="w-12 shrink-0 text-right tabular-nums text-muted-foreground">
            {fmtN(r.count)}
          </span>
        </div>
      ))}
      {rows.length === 0 && (
        <div className="text-xs text-muted-foreground">
          No tool-call data yet.
        </div>
      )}
    </div>
  );
}

function EfficiencyTable({
  rows,
  onSessionClick,
}: {
  rows: EfficiencyRow[];
  onSessionClick?: (id: string) => void;
}) {
  return (
    <table className="text-xs w-full">
      <thead className="text-muted-foreground">
        <tr>
          <th className="text-left">session · project</th>
          <th className="text-right">$/tool</th>
          <th className="text-right">cost</th>
          <th className="text-right">tools</th>
          <th className="text-right">success</th>
          <th className="text-right">fails</th>
          <th className="text-right">compacts</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => {
          const { root, worktree } = splitProject(r.project_path);
          const sr =
            r.success_rate === null
              ? null
              : Math.round(r.success_rate * 100);
          const srClass =
            sr === null
              ? "text-muted-foreground"
              : sr >= 95
                ? "text-green-700 dark:text-green-300"
                : sr >= 80
                  ? "text-yellow-700 dark:text-yellow-300"
                  : "text-destructive";
          return (
            <tr
              key={r.session_id}
              className="border-t border-border hover:bg-muted/50 cursor-pointer"
              onClick={() => onSessionClick?.(r.session_id)}
            >
              <td className="truncate max-w-[260px] py-1">
                <div className="font-mono text-[10px] text-muted-foreground">
                  {r.session_id.slice(0, 12)}…
                </div>
                <div className="truncate">
                  {root}
                  {worktree && (
                    <span className="text-muted-foreground"> · {worktree}</span>
                  )}
                </div>
              </td>
              <td className="text-right font-semibold tabular-nums">
                ${r.cost_per_tool.toFixed(3)}
              </td>
              <td className="text-right tabular-nums">${r.cost_usd.toFixed(2)}</td>
              <td className="text-right tabular-nums">{r.tool_call_count}</td>
              <td className={`text-right tabular-nums ${srClass}`}>
                {sr === null ? "—" : `${sr}%`}
              </td>
              <td className="text-right tabular-nums">
                {r.failures > 0 ? (
                  <span className="text-destructive">{r.failures}</span>
                ) : (
                  "—"
                )}
              </td>
              <td className="text-right tabular-nums">
                {r.compact_count > 0 ? r.compact_count : "—"}
              </td>
            </tr>
          );
        })}
        {rows.length === 0 && (
          <tr>
            <td colSpan={7} className="text-muted-foreground py-2">
              Not enough data yet.
            </td>
          </tr>
        )}
      </tbody>
    </table>
  );
}

function FileAccessRowExpandable({
  row,
  expanded,
  onToggle,
  onSessionClick,
}: {
  row: FileAccessRow;
  expanded: boolean;
  onToggle: () => void;
  onSessionClick?: (id: string) => void;
}) {
  const uses = useFileSessionUses(expanded ? row.path : null, 30);
  return (
    <>
      <tr
        className="border-t border-border cursor-pointer hover:bg-muted/40"
        onClick={onToggle}
      >
        <td className="py-1">
          <span className="inline-block w-4 text-muted-foreground">
            {expanded ? "▾" : "▸"}
          </span>
          <span className="font-medium">{basename(row.path)}</span>
        </td>
        <td className="truncate max-w-[260px] text-muted-foreground text-[10px]">
          {row.path}
        </td>
        <td className="text-right tabular-nums">{row.access_count}</td>
        <td className="text-right tabular-nums">{row.sessions_seen}</td>
      </tr>
      {expanded && (
        <tr className="bg-muted/30">
          <td colSpan={4} className="pl-8 py-1">
            {uses.isLoading && (
              <span className="text-muted-foreground text-[10px]">
                loading…
              </span>
            )}
            {uses.data && uses.data.length > 0 && (
              <table className="text-[10px] w-full">
                <thead className="text-muted-foreground">
                  <tr>
                    <th className="text-left">session · project</th>
                    <th className="text-right">accesses</th>
                  </tr>
                </thead>
                <tbody>
                  {uses.data.map((u) => {
                    const { root, worktree } = splitProject(u.project_path);
                    return (
                      <tr
                        key={u.session_id}
                        className="hover:underline cursor-pointer"
                        onClick={(e) => {
                          e.stopPropagation();
                          onSessionClick?.(u.session_id);
                        }}
                      >
                        <td className="py-0.5 truncate">
                          <span className="font-mono text-muted-foreground">
                            {u.session_id.slice(0, 8)}…
                          </span>
                          <span className="ml-2">
                            {root}
                            {worktree && (
                              <span className="text-muted-foreground">
                                {" · "}
                                {worktree}
                              </span>
                            )}
                          </span>
                        </td>
                        <td className="text-right tabular-nums">
                          {u.access_count}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            )}
            {uses.data && uses.data.length === 0 && (
              <span className="text-muted-foreground text-[10px]">
                no sessions touched this file in the last 30 days
              </span>
            )}
          </td>
        </tr>
      )}
    </>
  );
}

export default function BehaviorAnalysis({
  onSessionClick,
}: {
  onSessionClick?: (id: string) => void;
}) {
  const heatmap = useToolHeatmap(30);
  const topTools = useTopToolsByCalls(30, 10);
  const files = useFileAccess(30, 20);
  const warns = useLoopWarnings(30);
  const efficiency = useEfficiencySessions(30, 1.0, 10);
  const [expandedPath, setExpandedPath] = useState<string | null>(null);

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-1 lg:grid-cols-[auto_1fr] gap-4">
        <Card title="Tool-call frequency (week × hour, last 30 days)">
          <Heatmap cells={heatmap.data ?? []} />
        </Card>
        <Card title="Top tools by call count (last 30 days)">
          <TopToolsBars rows={topTools.data ?? []} />
        </Card>
      </div>

      <Card title="Cost-efficiency: priciest sessions per tool call (last 30 days)">
        <p className="text-[11px] text-muted-foreground mb-2">
          Sessions with a high <code className="font-mono">cost / tool_call</code> tend to be
          context-heavy or stuck. Sort signal helps spot
          where your dollars went per unit of work.
        </p>
        <EfficiencyTable
          rows={efficiency.data ?? []}
          onSessionClick={onSessionClick}
        />
      </Card>

      <div className="grid grid-cols-2 gap-3">
        <Card title="Most-accessed files (top 20) · click ▸ to see sessions">
          <table className="text-xs w-full">
            <thead className="text-muted-foreground">
              <tr>
                <th className="text-left">file</th>
                <th className="text-left">path</th>
                <th className="text-right">accesses</th>
                <th className="text-right">sessions</th>
              </tr>
            </thead>
            <tbody>
              {(files.data ?? []).map((f) => (
                <FileAccessRowExpandable
                  key={f.path}
                  row={f}
                  expanded={expandedPath === f.path}
                  onToggle={() =>
                    setExpandedPath(expandedPath === f.path ? null : f.path)
                  }
                  onSessionClick={onSessionClick}
                />
              ))}
              {(files.data ?? []).length === 0 && (
                <tr>
                  <td colSpan={4} className="text-muted-foreground py-2">
                    No file-access data yet.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </Card>

        <Card title={`Loop warnings (${warns.data?.length ?? 0})`}>
          <table className="text-xs w-full">
            <thead className="text-muted-foreground">
              <tr>
                <th className="text-left">kind</th>
                <th className="text-left">detail</th>
                <th className="text-right">count</th>
                <th className="text-left">session</th>
              </tr>
            </thead>
            <tbody>
              {(warns.data ?? []).map((w, i) => (
                <tr key={i} className="border-t border-border">
                  <td>
                    <span
                      className={`px-1.5 py-0.5 rounded text-[10px] ${w.kind === "repeated_read" ? "bg-yellow-500/20 text-yellow-700 dark:text-yellow-300" : "bg-red-500/20 text-red-700 dark:text-red-300"}`}
                      title={
                        w.kind === "repeated_read"
                          ? "Same file read ≥3 times in one session — context may be too small"
                          : "≥3 failures of the same tool in one session — possible thrash"
                      }
                    >
                      {w.kind}
                    </span>
                  </td>
                  <td className="max-w-[260px]" title={w.detail}>
                    {w.kind === "repeated_read" && w.detail.startsWith("/") ? (
                      <span>
                        <span className="font-medium">{basename(w.detail)}</span>
                        <span className="text-muted-foreground text-[10px] block truncate">
                          {w.detail}
                        </span>
                      </span>
                    ) : (
                      <span className="truncate block">{w.detail}</span>
                    )}
                  </td>
                  <td className="text-right">{w.count}</td>
                  <td
                    className="truncate max-w-[160px] cursor-pointer text-primary hover:underline"
                    onClick={() => onSessionClick?.(w.session_id)}
                  >
                    {w.session_id.slice(0, 12)}…
                  </td>
                </tr>
              ))}
              {(warns.data ?? []).length === 0 && (
                <tr><td colSpan={4} className="text-muted-foreground py-2">No loop patterns detected.</td></tr>
              )}
            </tbody>
          </table>
        </Card>
      </div>
    </div>
  );
}
