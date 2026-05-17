import { useState } from "react";
import { api, DryRunReport, InstallPreview } from "@/lib/tauri";

type Phase = "intro" | "preview" | "applied" | "verified" | "error";

export default function Welcome({ onDone }: { onDone: () => void }) {
  const [phase, setPhase] = useState<Phase>("intro");
  const [diff, setDiff] = useState<string>("");
  const [err, setErr] = useState<string>("");

  async function loadPreview() {
    try {
      const p = (await api.hookInstallPreview()) as InstallPreview;
      setDiff(p.planned_diff);
      setPhase("preview");
    } catch (e) {
      setErr(`${e}`);
      setPhase("error");
    }
  }

  async function applyInstall() {
    try {
      await api.hookInstallApply();
      setPhase("applied");
      const dr = (await api.dryRunCheck()) as DryRunReport;
      setPhase(dr.ok ? "verified" : "error");
      if (!dr.ok) setErr(dr.error ?? "dry-run failed");
    } catch (e) {
      setErr(`${e}`);
      setPhase("error");
    }
  }

  return (
    <div className="max-w-3xl mx-auto p-8 space-y-6">
      <h1 className="text-3xl font-semibold">Welcome to Vibe Observer</h1>
      <p className="text-muted-foreground">
        Observer captures Claude Code hook events into a local SQLite database so you
        can see where every token goes. All data stays on your machine.
      </p>

      {phase === "intro" && (
        <button
          className="px-4 py-2 rounded bg-primary text-primary-foreground"
          onClick={loadPreview}
        >
          Show me what will change
        </button>
      )}

      {phase === "preview" && (
        <>
          <pre className="text-xs bg-muted p-3 rounded max-h-64 overflow-auto">
            {diff}
          </pre>
          <div className="flex gap-2">
            <button
              className="px-4 py-2 rounded bg-primary text-primary-foreground"
              onClick={applyInstall}
            >
              Enable Observer
            </button>
            <button
              className="px-4 py-2 rounded border"
              onClick={() => setPhase("intro")}
            >
              Back
            </button>
          </div>
        </>
      )}

      {phase === "applied" && <p>Installing… running dry-run probe…</p>}

      {phase === "verified" && (
        <>
          <p className="text-green-600">✓ Hooks installed and verified.</p>
          <button
            className="px-4 py-2 rounded bg-primary text-primary-foreground"
            onClick={onDone}
          >
            Go to Dashboard
          </button>
        </>
      )}

      {phase === "error" && <p className="text-destructive">Error: {err}</p>}
    </div>
  );
}
