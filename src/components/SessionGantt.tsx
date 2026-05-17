import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { SessionSpan } from "@/lib/tauri";

type Kind = SessionSpan["kind"];

/** Two-tone palette per kind: normal + "slow" (top-decile gets darker). */
const KIND_COLORS: Record<Kind, { bar: string; barSlow: string }> = {
  user: { bar: "bg-blue-400", barSlow: "bg-blue-600" },
  assistant: { bar: "bg-violet-500", barSlow: "bg-violet-700" },
  tool: { bar: "bg-red-400", barSlow: "bg-red-600" },
  compact: { bar: "bg-slate-400", barSlow: "bg-slate-600" },
  session_start: { bar: "bg-emerald-500", barSlow: "bg-emerald-700" },
};

function fmtDur(s: number): string {
  if (s >= 60) return `${(s / 60).toFixed(1)}m`;
  if (s >= 10) return `${s.toFixed(1)}s`;
  if (s >= 1) return `${s.toFixed(2)}s`;
  return `${(s * 1000).toFixed(0)}ms`;
}

function fmtAxis(s: number): string {
  if (s >= 3600) return `${(s / 3600).toFixed(1)}h`;
  if (s >= 60) return `${(s / 60).toFixed(0)}m`;
  if (s >= 1) return `${s.toFixed(2)}s`.replace(/\.?0+$/, "s");
  return `${(s * 1000).toFixed(0)}ms`;
}

function chooseTickInterval(totalSec: number): number {
  const cs = [
    0.05, 0.1, 0.25, 0.5, 1, 2, 5, 10, 30, 60, 120, 300, 600, 1800, 3600,
  ];
  for (const c of cs) if (totalSec / c <= 10) return c;
  return 7200;
}

function percentile(sorted: number[], p: number): number {
  if (sorted.length === 0) return 0;
  const idx = Math.min(sorted.length - 1, Math.floor(sorted.length * p));
  return sorted[idx];
}

const LEFT_PAD = 80; // px reserved at the left of the chart so 0s tick fits

export function SessionGantt({
  spans,
  onItemClick,
}: {
  spans: SessionSpan[];
  onItemClick?: (timelineIdx: number | null) => void;
}) {
  const totalSec = useMemo(
    () =>
      spans.length === 0
        ? 1
        : Math.max(...spans.map((s) => s.start_sec + s.duration_sec), 1),
    [spans],
  );

  const containerRef = useRef<HTMLDivElement>(null);
  const scrollRef = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState<number>(8);
  const [autoFit, setAutoFit] = useState(true);
  const focusIdxRef = useRef<number | null>(null);

  useLayoutEffect(() => {
    if (!autoFit) return;
    const containerWidth = containerRef.current?.clientWidth ?? 800;
    const usable = Math.max(200, containerWidth - LEFT_PAD - 120);
    setScale(Math.max(0.2, usable / totalSec));
  }, [totalSec, autoFit]);

  const stats = useMemo(() => {
    const durs = spans.filter((s) => s.duration_sec > 0).map((s) => s.duration_sec);
    const sorted = [...durs].sort((a, b) => a - b);
    return {
      total: totalSec,
      p50: percentile(sorted, 0.5),
      p90: percentile(sorted, 0.9),
      max: sorted[sorted.length - 1] ?? 0,
      slowThreshold: percentile(sorted, 0.9),
    };
  }, [spans, totalSec]);

  function jumpToSlowest() {
    const slow = spans
      .map((s, i) => ({ i, dur: s.duration_sec }))
      .filter((x) => x.dur >= stats.slowThreshold && x.dur > 0)
      .map((x) => x.i);
    if (slow.length === 0) return;
    const cur = focusIdxRef.current ?? -1;
    const nextPos = slow.findIndex((i) => i > cur);
    const next = nextPos === -1 ? slow[0] : slow[nextPos];
    focusIdxRef.current = next;
    const s = spans[next];
    if (scrollRef.current) {
      const left = LEFT_PAD + s.start_sec * scale - 120;
      scrollRef.current.scrollTo({ left: Math.max(0, left), behavior: "smooth" });
      const rowTop = next * 22;
      scrollRef.current.scrollTo({ top: Math.max(0, rowTop - 80) });
    }
    onItemClick?.(s.timeline_idx);
  }

  const chartWidth = LEFT_PAD + totalSec * scale + 240; // 240 = room for trailing labels
  const tickInterval = chooseTickInterval(totalSec);
  const ticks: number[] = [];
  for (let t = 0; t <= totalSec + 1e-9; t += tickInterval) ticks.push(t);

  return (
    <div ref={containerRef} className="space-y-2">
      {/* Single-line header: just the headline numbers + zoom + jump */}
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px]">
        <span>
          <span className="text-muted-foreground">total </span>
          <span className="font-semibold tabular-nums">{fmtDur(stats.total)}</span>
        </span>
        <span>
          <span className="text-muted-foreground">p50 </span>
          <span className="font-semibold tabular-nums">{fmtDur(stats.p50)}</span>
        </span>
        <span>
          <span className="text-muted-foreground">p90 </span>
          <span className="font-semibold tabular-nums">{fmtDur(stats.p90)}</span>
        </span>
        <span>
          <span className="text-muted-foreground">max </span>
          <span className="font-semibold tabular-nums text-amber-700 dark:text-amber-300">
            {fmtDur(stats.max)}
          </span>
        </span>
        <span className="text-muted-foreground">·</span>
        <span className="text-muted-foreground">{spans.length} spans</span>

        <span className="ml-auto inline-flex items-center gap-1 text-[10px] text-muted-foreground">
          <button
            className="px-1.5 rounded border"
            onClick={() => {
              setAutoFit(false);
              setScale((v) => Math.max(0.2, v / 1.5));
            }}
          >
            −
          </button>
          <button
            className="px-1.5 rounded border"
            onClick={() => {
              setAutoFit(false);
              setScale((v) => Math.min(800, v * 1.5));
            }}
          >
            +
          </button>
          <button
            className="px-1.5 rounded border"
            onClick={() => setAutoFit(true)}
          >
            fit
          </button>
          {stats.max >= stats.p90 && stats.p90 > 0 && (
            <button
              className="ml-2 px-2 py-0.5 rounded border bg-amber-500/10 text-amber-700 dark:text-amber-300"
              onClick={jumpToSlowest}
            >
              ⏭ slow
            </button>
          )}
        </span>
      </div>

      <div
        ref={scrollRef}
        className="border border-border rounded overflow-x-auto overflow-y-auto max-h-[480px] bg-background"
      >
        {/* Sticky time axis */}
        <div
          className="relative h-6 border-b border-border bg-background sticky top-0 z-10"
          style={{ width: chartWidth }}
        >
          {ticks.map((t) => (
            <div
              key={t}
              className="absolute top-0 bottom-0 text-[10px] text-muted-foreground"
              style={{ left: LEFT_PAD + t * scale }}
            >
              <span className="absolute -left-px top-0 bottom-0 border-l border-border" />
              <span className="absolute left-1 top-0.5 whitespace-nowrap">
                {fmtAxis(t)}
              </span>
            </div>
          ))}
        </div>

        {/* Rows */}
        <div className="relative" style={{ width: chartWidth }}>
          {spans.map((s) => {
            const isSlow =
              s.duration_sec > 0 && s.duration_sec >= stats.slowThreshold;
            const colors = KIND_COLORS[s.kind];
            const barColor = isSlow ? colors.barSlow : colors.bar;
            const isInstantaneous = s.duration_sec < 0.005;
            const w = isInstantaneous ? 3 : Math.max(s.duration_sec * scale, 2);
            const left = LEFT_PAD + s.start_sec * scale;
            const errorRing = s.success === false ? "ring-2 ring-red-500" : "";
            return (
              <div
                key={s.idx}
                className="relative h-[22px] hover:bg-muted/20 border-b border-border/30 last:border-b-0"
              >
                {/* Duration: positioned to end right before the bar's left edge */}
                <span
                  className={`absolute top-1 text-[10px] tabular-nums pointer-events-none whitespace-nowrap ${
                    isSlow
                      ? "text-amber-700 dark:text-amber-300 font-semibold"
                      : "text-muted-foreground"
                  }`}
                  style={{
                    left: left - 4,
                    transform: "translateX(-100%)",
                  }}
                >
                  {fmtDur(s.duration_sec)}
                </span>

                {/* The bar */}
                <button
                  type="button"
                  onClick={() => onItemClick?.(s.timeline_idx)}
                  className={`absolute top-1 h-3.5 rounded-sm ${barColor} ${errorRing} cursor-pointer hover:brightness-110`}
                  style={{ left, width: w, minWidth: 3 }}
                  title={`${s.label}\nstart: ${s.start_ts}\nduration: ${fmtDur(s.duration_sec)}`}
                  aria-label={`${s.kind} ${s.label} ${fmtDur(s.duration_sec)}`}
                />

                {/* Label: positioned to start right after the bar's right edge */}
                <span
                  className="absolute top-1 text-[10px] pointer-events-none whitespace-nowrap text-foreground/80 max-w-[220px] truncate"
                  style={{ left: left + w + 6 }}
                >
                  {s.label}
                </span>
              </div>
            );
          })}
          {spans.length === 0 && (
            <div className="p-4 text-xs text-muted-foreground">
              No spans to render.
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
