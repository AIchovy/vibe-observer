import { useState } from "react";
import { Card } from "@/components/Card";
import { Tabs, TabPanel } from "@/components/Tabs";
import { useSummary, useUserSettings } from "@/lib/hooks";
import CostAttribution from "./sections/CostAttribution";
import TokenDetail from "./sections/TokenDetail";
import BehaviorAnalysis from "./sections/BehaviorAnalysis";

type Section = "cost" | "tokens" | "behavior";

function fmtT(v: number) {
  if (v >= 1e9) return `${(v / 1e9).toFixed(2)}B`;
  if (v >= 1e6) return `${(v / 1e6).toFixed(2)}M`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
  return `${v}`;
}

export default function Dashboard({
  onSessionClick,
}: {
  onSessionClick: (id: string) => void;
}) {
  const s = useSummary();
  const settings = useUserSettings();
  const [section, setSection] = useState<Section>("cost");

  const TABS: { value: Section; label: string }[] = [
    { value: "cost", label: "Cost attribution" },
    { value: "tokens", label: "Token detail" },
    { value: "behavior", label: "Behavior analysis" },
  ];

  const isSubscription = settings.data?.effective_mode === "subscription";
  const monthlyFee = settings.data?.subscription_monthly_usd ?? 200;
  const planLabel = settings.data?.subscription_plan ?? "team";
  const monthValue = s.data?.month_cost_usd ?? 0;
  const monthRoi = monthlyFee > 0 ? monthValue / monthlyFee : 0;

  return (
    <div className="p-6 space-y-4">
      {/* Mode banner explaining what the numbers mean */}
      {isSubscription && (
        <div className="border border-border rounded p-3 bg-blue-500/5 text-xs">
          <div className="flex items-center gap-2">
            <span className="px-1.5 py-0.5 rounded text-[10px] bg-blue-500/20 text-blue-700 dark:text-blue-300">
              subscription mode
            </span>
            <span>
              Showing <strong>API-list-price equivalents</strong> for your{" "}
              <strong>{planLabel}</strong> plan (${monthlyFee.toFixed(0)}/mo).
              The dollar figures are <strong>not</strong> what you pay — they're
              what you <em>would</em> pay at Anthropic API rates. Higher number
              = more value extracted from your subscription.
            </span>
          </div>
        </div>
      )}

      <div className="grid grid-cols-3 gap-3">
        {isSubscription ? (
          <>
            <Card title="Today's API-equivalent value">
              <div className="text-3xl font-semibold">
                ${s.data?.today_cost_usd.toFixed(2) ?? "—"}
              </div>
              <div className="text-xs text-muted-foreground mt-1">
                {fmtT(s.data?.today_tokens ?? 0)} tokens used today
              </div>
            </Card>
            <Card title="This month's value vs your $/mo">
              <div className="text-3xl font-semibold">
                ${monthValue.toFixed(2)}
              </div>
              <div className="text-xs text-muted-foreground mt-1">
                you pay <span className="font-semibold">${monthlyFee.toFixed(0)}/mo</span>{" "}
                <span
                  className={`ml-1 ${monthRoi >= 1 ? "text-green-700 dark:text-green-300" : "text-amber-700 dark:text-amber-300"}`}
                >
                  · {monthRoi >= 1 ? `${monthRoi.toFixed(1)}× ROI` : `${(monthRoi * 100).toFixed(0)}% utilised`}
                </span>
              </div>
            </Card>
            <Card title="All-time API-equivalent value">
              <div className="text-3xl font-semibold">
                ${s.data?.total_cost_usd.toFixed(2) ?? "—"}
              </div>
              <div className="text-xs text-muted-foreground mt-1">
                {s.data?.total_sessions ?? 0} sessions · {s.data?.total_projects ?? 0} projects
              </div>
            </Card>
          </>
        ) : (
          <>
            <Card title="Today">
              <div className="text-3xl font-semibold">
                ${s.data?.today_cost_usd.toFixed(2) ?? "—"}
              </div>
              <div className="text-xs text-muted-foreground mt-1">USD spent today</div>
            </Card>
            <Card title="This month">
              <div className="text-3xl font-semibold">
                ${monthValue.toFixed(2)}
              </div>
              <div className="text-xs text-muted-foreground mt-1">USD month-to-date</div>
            </Card>
            <Card title="All time">
              <div className="text-3xl font-semibold">
                ${s.data?.total_cost_usd.toFixed(2) ?? "—"}
              </div>
              <div className="text-xs text-muted-foreground mt-1">
                {s.data?.total_sessions ?? 0} sessions · {s.data?.total_projects ?? 0} projects
              </div>
            </Card>
          </>
        )}
      </div>

      <Tabs tabs={TABS} value={section} onChange={setSection} />
      <TabPanel>
        {section === "cost" && <CostAttribution onSessionClick={onSessionClick} />}
        {section === "tokens" && <TokenDetail onSessionClick={onSessionClick} />}
        {section === "behavior" && <BehaviorAnalysis onSessionClick={onSessionClick} />}
      </TabPanel>
    </div>
  );
}
