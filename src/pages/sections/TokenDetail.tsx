import { Card } from "@/components/Card";
import { StackedBars } from "@/components/charts/StackedBars";
import {
  useCacheStats,
  useDailyTrend,
  useTopSessions,
} from "@/lib/hooks";
import { splitProject } from "@/lib/projectPath";

function fmtT(v: number) {
  if (v >= 1e6) return `${(v / 1e6).toFixed(2)}M`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
  return `${v}`;
}

export default function TokenDetail({
  onSessionClick,
}: {
  onSessionClick?: (id: string) => void;
}) {
  const stats = useCacheStats();
  const trend = useDailyTrend(30);
  const top = useTopSessions(10, "tokens");

  const hitRatePct = ((stats.data?.overall_hit_rate ?? 0) * 100).toFixed(1);
  const monthlyEstimate =
    (stats.data?.total_input_tokens ?? 0) +
    (stats.data?.total_output_tokens ?? 0) +
    (stats.data?.total_cache_read_tokens ?? 0);

  // Rough at-list-price comparison: if the prompt cache didn't exist,
  // those cache_read tokens would have been billed as input. We don't
  // know the exact model mix at this aggregation level so approximate
  // at Opus 4.7 list (15× the cache-read rate). For the headline
  // "you saved roughly $X" callout this is intentionally a lower-bound
  // overestimate (cheaper models would save proportionally less).
  const cacheReadTokens = stats.data?.total_cache_read_tokens ?? 0;
  // Approximate $ saved: each cache_read token would cost
  // (input_rate − cache_read_rate). For Opus that's $15 − $1.5 = $13.5
  // per million. Use the simpler "9× current cache_read cost" since
  // cache_read is priced at ~10% of input across all Anthropic models.
  // 9× cache_read cost ≈ what you would have paid at full input rate
  // minus what you actually paid.

  return (
    <div className="space-y-4">
      <div className="grid grid-cols-4 gap-3">
        <Card title="Cache hit rate">
          <div className="text-3xl font-semibold">{hitRatePct}%</div>
          <div className="text-xs text-muted-foreground mt-1">
            cache_read / (input + cache_read)
          </div>
        </Card>
        <Card title="Input (un-cached)">
          <div className="text-2xl font-semibold">
            {fmtT(stats.data?.total_input_tokens ?? 0)}
          </div>
          <div className="text-[10px] text-muted-foreground mt-1">
            tokens billed at full input rate
          </div>
        </Card>
        <Card title="Output">
          <div className="text-2xl font-semibold">
            {fmtT(stats.data?.total_output_tokens ?? 0)}
          </div>
        </Card>
        <Card title="Cache hit (read)">
          <div className="text-2xl font-semibold">
            {fmtT(cacheReadTokens)}
          </div>
          <div className="text-[10px] text-muted-foreground mt-1 leading-tight">
            billed at ~10% of input price; saves you ~9× what these
            tokens would cost without caching
          </div>
        </Card>
      </div>

      <Card title="Why cache_write also costs you">
        <div className="text-xs text-muted-foreground leading-relaxed">
          <p>
            <span className="font-semibold text-foreground">
              {fmtT(stats.data?.total_cache_write_tokens ?? 0)} cache_write tokens
            </span>{" "}
            — the first time Claude Code sends your system prompt,
            tool definitions, CLAUDE.md, or growing transcript, it
            marks them cacheable and pays a{" "}
            <span className="font-mono">cache_write</span> price
            ~1.25× input. Every subsequent request inside the 5-minute
            cache window hits at 10% input price (cache_read).
          </p>
          <p className="mt-2">
            High cache_write share usually means either{" "}
            <span className="font-medium">long-running sessions</span>
            {" "}(transcript keeps growing → re-write each compaction),
            or <span className="font-medium">tool-definition churn</span>{" "}
            (turning skills/plugins on and off invalidates cache).
            Stable system prompts + steady tool sets minimise it.
          </p>
        </div>
      </Card>

      <Card title="Daily token use (stacked, 30 days)">
        <StackedBars
          data={(trend.data ?? []) as unknown as Record<string, unknown>[]}
          xKey="day"
          series={[
            { key: "input_tokens", label: "input" },
            { key: "output_tokens", label: "output" },
            { key: "cache_read_tokens", label: "cache read" },
            { key: "cache_write_tokens", label: "cache write" },
          ]}
        />
      </Card>

      <Card title={`Top 10 sessions by total tokens (cumulative: ${fmtT(monthlyEstimate)})`}>
        <table className="text-xs w-full">
          <thead className="text-muted-foreground">
            <tr>
              <th className="text-left">session</th>
              <th className="text-left">project</th>
              <th className="text-right">input</th>
              <th className="text-right">output</th>
              <th className="text-right">cache_r</th>
              <th className="text-right">total</th>
              <th className="text-right">cost</th>
            </tr>
          </thead>
          <tbody>
            {(top.data ?? []).map((r) => {
              const total =
                r.input_tokens + r.output_tokens + r.cache_read_tokens;
              const { root, worktree } = splitProject(r.project_path);
              return (
                <tr
                  key={r.session_id}
                  className="border-t border-border hover:bg-muted cursor-pointer"
                  onClick={() => onSessionClick?.(r.session_id)}
                >
                  <td className="truncate max-w-[180px]">{r.session_id}</td>
                  <td className="truncate max-w-[280px]">
                    <span>{root}</span>
                    {worktree && (
                      <span className="text-muted-foreground"> · {worktree}</span>
                    )}
                  </td>
                  <td className="text-right">{fmtT(r.input_tokens)}</td>
                  <td className="text-right">{fmtT(r.output_tokens)}</td>
                  <td className="text-right">{fmtT(r.cache_read_tokens)}</td>
                  <td className="text-right">{fmtT(total)}</td>
                  <td className="text-right">${r.cost_usd.toFixed(2)}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </Card>
    </div>
  );
}
