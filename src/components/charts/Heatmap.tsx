type Cell = { day_of_week: number; hour: number; count: number };

const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

export function Heatmap({ cells }: { cells: Cell[] }) {
  const grid: number[][] = Array.from({ length: 7 }, () => Array(24).fill(0));
  let max = 0;
  for (const c of cells) {
    const d = Math.max(0, Math.min(6, c.day_of_week));
    const h = Math.max(0, Math.min(23, c.hour));
    grid[d][h] = c.count;
    if (c.count > max) max = c.count;
  }
  // Floor empty cells at a small alpha so the grid is always visible.
  // Use a gentle non-linear ramp so low-but-nonzero values stand out from 0.
  const intensity = (v: number) => {
    if (max === 0 || v === 0) return 0;
    return 0.15 + 0.85 * Math.sqrt(v / max);
  };

  return (
    <div className="overflow-x-auto">
      <table className="text-[10px] border-collapse">
        <thead>
          <tr>
            <th className="w-10" />
            {Array.from({ length: 24 }).map((_, h) => (
              <th
                key={h}
                className="px-1 text-muted-foreground font-normal"
                style={{ minWidth: 18 }}
              >
                {h % 6 === 0 ? h : ""}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {DAYS.map((label, d) => (
            <tr key={label}>
              <td className="pr-2 text-muted-foreground text-right">{label}</td>
              {grid[d].map((v, h) => {
                const a = intensity(v);
                const isEmpty = v === 0;
                return (
                  <td key={h} className="p-px">
                    <div
                      title={`${label} ${h.toString().padStart(2, "0")}:00 — ${v} calls`}
                      style={{
                        width: 18,
                        height: 18,
                        // Empty cells: a faint outline-only square so the
                        // user can still tell "this slot exists, zero calls"
                        // rather than the whole row blending into the card.
                        backgroundColor: isEmpty
                          ? "hsl(var(--muted))"
                          : `rgba(37, 99, 235, ${a.toFixed(3)})`,
                        outline: isEmpty
                          ? "1px solid hsl(var(--border))"
                          : "none",
                        borderRadius: 3,
                      }}
                    />
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
      <div className="mt-2 flex items-center gap-2 text-[10px] text-muted-foreground">
        <span>less</span>
        {[0, 0.2, 0.4, 0.6, 0.8, 1].map((t) => (
          <div
            key={t}
            style={{
              width: 14,
              height: 12,
              backgroundColor:
                t === 0
                  ? "hsl(var(--muted))"
                  : `rgba(37, 99, 235, ${(0.15 + 0.85 * t).toFixed(3)})`,
              outline: t === 0 ? "1px solid hsl(var(--border))" : "none",
              borderRadius: 2,
            }}
          />
        ))}
        <span>more</span>
        {max > 0 && (
          <span className="ml-2">peak: {max} calls / hour</span>
        )}
      </div>
    </div>
  );
}
