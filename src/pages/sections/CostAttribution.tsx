import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Card } from "@/components/Card";
import { Tabs, TabPanel } from "@/components/Tabs";
import { LineTrend } from "@/components/charts/LineTrend";
import { PieBreakdown } from "@/components/charts/PieBreakdown";
import {
  useCostByModel,
  useCostByProject,
  useCostByTool,
  useDailyTrend,
  useTopSessions,
} from "@/lib/hooks";
import { api, type BreakdownRow } from "@/lib/tauri";
import { splitProject } from "@/lib/projectPath";

type Sub = "project" | "session" | "model" | "tool";

function fmtCost(v: number) {
  return `$${v.toFixed(2)}`;
}

function fmtTokens(v: number) {
  if (v >= 1e6) return `${(v / 1e6).toFixed(2)}M`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
  return `${v}`;
}

function FlatRow({
  row,
  max,
  indent = false,
  highlight = false,
  showTokens = true,
}: {
  row: BreakdownRow;
  max: number;
  indent?: boolean;
  highlight?: boolean;
  showTokens?: boolean;
}) {
  return (
    <tr className={`border-t border-border ${highlight ? "bg-muted/30" : ""}`}>
      <td className={`truncate max-w-[260px] py-1 ${indent ? "pl-8" : ""}`}>
        {row.key}
      </td>
      <td className="text-right">{fmtCost(row.cost_usd)}</td>
      {showTokens && (
        <td className="text-right">
          {row.tokens > 0 ? (
            fmtTokens(row.tokens)
          ) : (
            <span className="text-muted-foreground">—</span>
          )}
        </td>
      )}
      <td className="text-right">{row.count}</td>
      <td className="w-32 pl-2">
        <div className="h-2 bg-muted rounded overflow-hidden">
          <div
            className="h-2 bg-primary"
            style={{ width: `${(row.cost_usd / max) * 100}%` }}
          />
        </div>
      </td>
    </tr>
  );
}

function ProjectRow({
  row,
  max,
  showTokens = true,
}: {
  row: BreakdownRow;
  max: number;
  showTokens?: boolean;
}) {
  const [expanded, setExpanded] = useState(false);
  const children = (row.children_count ?? 0);
  const isExpandable = children > 1;
  const wt = useQuery({
    queryKey: ["project_worktrees", row.key],
    queryFn: () => api.projectWorktrees(row.key, 30),
    enabled: expanded,
  });

  return (
    <>
      <tr
        className={`border-t border-border ${isExpandable ? "cursor-pointer hover:bg-muted/40" : ""}`}
        onClick={() => isExpandable && setExpanded((v) => !v)}
      >
        <td className="truncate max-w-[300px] py-1">
          {isExpandable ? (
            <span className="inline-block w-4 text-muted-foreground">
              {expanded ? "▾" : "▸"}
            </span>
          ) : (
            <span className="inline-block w-4" />
          )}
          {row.key}
          {isExpandable && (
            <span className="ml-2 text-xs text-muted-foreground">
              · {children} worktrees
            </span>
          )}
        </td>
        <td className="text-right">{fmtCost(row.cost_usd)}</td>
        {showTokens && (
          <td className="text-right">
            {row.tokens > 0 ? (
              fmtTokens(row.tokens)
            ) : (
              <span className="text-muted-foreground">—</span>
            )}
          </td>
        )}
        <td className="text-right">{row.count}</td>
        <td className="w-32 pl-2">
          <div className="h-2 bg-muted rounded overflow-hidden">
            <div
              className="h-2 bg-primary"
              style={{ width: `${(row.cost_usd / max) * 100}%` }}
            />
          </div>
        </td>
      </tr>
      {expanded &&
        wt.data?.map((child) => {
          const isRoot = child.key === row.key;
          const label = isRoot
            ? `${row.key}  (root, no worktree)`
            : (child.key.replace(`${row.key}/.claude/worktrees/`, "→ ") ||
                child.key);
          return (
            <FlatRow
              key={child.key}
              row={{ ...child, key: label }}
              max={max}
              indent
              highlight
              showTokens={showTokens}
            />
          );
        })}
      {expanded && wt.isLoading && (
        <tr>
          <td colSpan={showTokens ? 5 : 4} className="py-1 pl-8 text-xs text-muted-foreground">
            loading worktrees…
          </td>
        </tr>
      )}
    </>
  );
}

function BreakdownTable({
  rows,
  labelHeader,
  variant = "flat",
  showTokens = true,
  countHeader = "sessions",
}: {
  rows: BreakdownRow[];
  labelHeader: string;
  variant?: "flat" | "project";
  /** Hide the tokens column entirely — used for By-Tool where we
   *  don't track per-tool tokens and showing 0 is misleading. */
  showTokens?: boolean;
  /** What the count column means in this view (sessions / calls). */
  countHeader?: string;
}) {
  const max = Math.max(...rows.map((r) => r.cost_usd), 0.0001);
  return (
    <table className="text-xs w-full">
      <thead className="text-muted-foreground">
        <tr>
          <th className="text-left py-1">{labelHeader}</th>
          <th className="text-right">cost</th>
          {showTokens && <th className="text-right">tokens</th>}
          <th className="text-right">{countHeader}</th>
          <th></th>
        </tr>
      </thead>
      <tbody>
        {variant === "project"
          ? rows.map((r) => (
              <ProjectRow key={r.key} row={r} max={max} showTokens={showTokens} />
            ))
          : rows.map((r) => (
              <FlatRow key={r.key} row={r} max={max} showTokens={showTokens} />
            ))}
      </tbody>
    </table>
  );
}

export default function CostAttribution({
  onSessionClick,
}: {
  onSessionClick?: (id: string) => void;
}) {
  const [sub, setSub] = useState<Sub>("project");
  const trend = useDailyTrend(30);
  const proj = useCostByProject(30);
  const model = useCostByModel(30);
  const tool = useCostByTool(30);

  const TABS: { value: Sub; label: string }[] = [
    { value: "project", label: "By project" },
    { value: "session", label: "By session" },
    { value: "model", label: "By model" },
    { value: "tool", label: "By tool" },
  ];

  return (
    <div className="space-y-4">
      <Card title="Daily cost trend (30 days)">
        <LineTrend
          data={(trend.data ?? []) as unknown as Record<string, unknown>[]}
          xKey="day"
          yKey="cost_usd"
          yLabel="USD"
        />
      </Card>
      <Card title="Cost breakdown">
        <Tabs tabs={TABS} value={sub} onChange={setSub} />
        <TabPanel>
          {sub === "project" && (
            <BreakdownTable
              rows={proj.data ?? []}
              labelHeader="project (click ▸ to expand worktrees)"
              variant="project"
            />
          )}
          {sub === "model" && (
            <div className="grid grid-cols-2 gap-4">
              <BreakdownTable rows={model.data ?? []} labelHeader="model" />
              <PieBreakdown
                data={(model.data ?? []).map((r) => ({
                  key: r.key,
                  value: r.cost_usd,
                }))}
              />
            </div>
          )}
          {sub === "tool" && (
            <div className="grid grid-cols-2 gap-4">
              <BreakdownTable
                rows={tool.data ?? []}
                labelHeader="tool"
                showTokens={false}
                countHeader="calls"
              />
              <PieBreakdown
                data={(tool.data ?? []).map((r) => ({
                  key: r.key,
                  value: r.cost_usd,
                }))}
              />
            </div>
          )}
          {sub === "session" && (
            <SessionBreakdown onSessionClick={onSessionClick} />
          )}
        </TabPanel>
      </Card>
    </div>
  );
}

function SessionBreakdown({
  onSessionClick,
}: {
  onSessionClick?: (id: string) => void;
}) {
  const top = useTopSessions(50, "cost");
  return (
    <table className="text-xs w-full">
      <thead className="text-muted-foreground">
        <tr>
          <th className="text-left">session</th>
          <th className="text-left">project · worktree</th>
          <th className="text-left">model</th>
          <th className="text-right">cost</th>
          <th className="text-right">tools</th>
        </tr>
      </thead>
      <tbody>
        {(top.data ?? []).map((r) => {
          const { root, worktree } = splitProject(r.project_path);
          return (
            <tr
              key={r.session_id}
              className="border-t border-border hover:bg-muted cursor-pointer"
              onClick={() => onSessionClick?.(r.session_id)}
            >
              <td className="truncate max-w-[180px]">{r.session_id}</td>
              <td className="truncate max-w-[300px]">
                <span>{root}</span>
                {worktree && (
                  <span className="text-muted-foreground"> · {worktree}</span>
                )}
              </td>
              <td>{r.model ?? "-"}</td>
              <td className="text-right">{fmtCost(r.cost_usd)}</td>
              <td className="text-right">{r.tool_call_count}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
