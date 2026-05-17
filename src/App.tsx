import { useState } from "react";
import { useLiveRefresh } from "@/lib/hooks";
import { BackfillBanner } from "@/components/BackfillBanner";
import Welcome from "@/pages/Welcome";
import Transparency from "@/pages/Transparency";
import Dashboard from "@/pages/Dashboard";
import SessionDetail from "@/pages/SessionDetail";

type Tab = "welcome" | "dashboard" | "transparency";
type Route = { kind: "tab"; tab: Tab } | { kind: "session"; id: string };

export default function App() {
  useLiveRefresh();
  const [route, setRoute] = useState<Route>({ kind: "tab", tab: "dashboard" });

  const goTab = (t: Tab) => setRoute({ kind: "tab", tab: t });
  const goSession = (id: string) => setRoute({ kind: "session", id });

  const currentTab = route.kind === "tab" ? route.tab : "dashboard";

  return (
    <div className="min-h-full">
      <nav className="flex gap-1 border-b border-border px-4 py-2 text-sm">
        {(["welcome", "dashboard", "transparency"] as const).map((t) => (
          <button
            key={t}
            onClick={() => goTab(t)}
            className={`px-3 py-1 rounded ${currentTab === t && route.kind === "tab" ? "bg-muted" : ""}`}
          >
            {t}
          </button>
        ))}
      </nav>
      <BackfillBanner />

      {route.kind === "session" && (
        <SessionDetail sessionId={route.id} onBack={() => goTab("dashboard")} />
      )}
      {route.kind === "tab" && route.tab === "welcome" && (
        <Welcome onDone={() => goTab("dashboard")} />
      )}
      {route.kind === "tab" && route.tab === "dashboard" && (
        <Dashboard onSessionClick={goSession} />
      )}
      {route.kind === "tab" && route.tab === "transparency" && <Transparency />}
    </div>
  );
}
