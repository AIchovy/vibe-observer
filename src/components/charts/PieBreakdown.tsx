import { PieChart, Pie, Cell, Tooltip, ResponsiveContainer } from "recharts";

const PALETTE = [
  "#2563eb",
  "#16a34a",
  "#dc2626",
  "#9333ea",
  "#ea580c",
  "#0891b2",
  "#65a30d",
  "#db2777",
  "#475569",
  "#0d9488",
];

type Datum = { key: string; value: number };

function fmtUsd(v: number): string {
  if (v >= 1000) return `$${v.toFixed(0)}`;
  if (v >= 1) return `$${v.toFixed(2)}`;
  if (v >= 0.01) return `$${v.toFixed(3)}`;
  return `$${v.toFixed(4)}`;
}

export function PieBreakdown({
  data,
  height = 260,
  /** Threshold in [0..1]: slices with share below this don't get a label. */
  labelThreshold = 0.03,
}: {
  data: Datum[];
  height?: number;
  labelThreshold?: number;
}) {
  const total = data.reduce((s, d) => s + d.value, 0) || 1;
  const dataWithPct = data.map((d) => ({ ...d, pct: d.value / total }));

  // recharts custom label: only draw for slices >= threshold, with a clean
  // formatted value instead of a raw float.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const renderLabel = (props: any) => {
    const cx = props?.cx as number | undefined;
    const cy = props?.cy as number | undefined;
    const midAngle = props?.midAngle as number | undefined;
    const outerRadius = props?.outerRadius as number | undefined;
    const index = props?.index as number | undefined;
    if (
      cx === undefined ||
      cy === undefined ||
      midAngle === undefined ||
      outerRadius === undefined ||
      index === undefined
    )
      return null;
    const d = dataWithPct[index];
    if (!d || d.pct < labelThreshold) return null;
    const RAD = Math.PI / 180;
    const r = outerRadius + 14;
    const x = cx + r * Math.cos(-midAngle * RAD);
    const y = cy + r * Math.sin(-midAngle * RAD);
    return (
      <text
        x={x}
        y={y}
        fill="hsl(var(--foreground))"
        fontSize={11}
        textAnchor={x > cx ? "start" : "end"}
        dominantBaseline="central"
      >
        {fmtUsd(d.value)}{" "}
        <tspan fill="hsl(var(--muted-foreground))">
          {(d.pct * 100).toFixed(0)}%
        </tspan>
      </text>
    );
  };

  // Sort so largest slice renders first (more predictable label placement).
  const sorted = [...dataWithPct].sort((a, b) => b.value - a.value);

  // Belt: a vertical legend for *all* slices (incl. ones too small to label).
  return (
    <div className="flex items-center gap-3">
      <div className="flex-1 min-w-0">
        <ResponsiveContainer width="100%" height={height}>
          <PieChart>
            <Pie
              data={sorted}
              dataKey="value"
              nameKey="key"
              outerRadius={88}
              labelLine={false}
              label={renderLabel}
              isAnimationActive={false}
            >
              {sorted.map((_, i) => (
                <Cell key={i} fill={PALETTE[i % PALETTE.length]} />
              ))}
            </Pie>
            <Tooltip
              formatter={(v, _name, payload) => {
                const num = typeof v === "number" ? v : Number(v);
                const pct = payload?.payload?.pct;
                return [
                  `${fmtUsd(num)}${typeof pct === "number" ? ` · ${(pct * 100).toFixed(1)}%` : ""}`,
                  payload?.payload?.key ?? "",
                ];
              }}
            />
          </PieChart>
        </ResponsiveContainer>
      </div>
      <ul className="w-44 shrink-0 text-[11px] space-y-1">
        {sorted.slice(0, 10).map((d, i) => (
          <li key={d.key} className="flex items-center gap-1.5">
            <span
              className="inline-block w-2.5 h-2.5 rounded-sm shrink-0"
              style={{ background: PALETTE[i % PALETTE.length] }}
            />
            <span className="flex-1 min-w-0 truncate" title={d.key}>
              {d.key}
            </span>
            <span className="text-muted-foreground tabular-nums shrink-0">
              {fmtUsd(d.value)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
