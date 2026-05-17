import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Card } from "@/components/Card";
import {
  useObserverStatus,
  useTransparency,
  useUserSettings,
} from "@/lib/hooks";
import { api, type HookHealthRow, type UserSettings } from "@/lib/tauri";

const PLAN_DEFAULTS: Record<UserSettings["subscription_plan"], number> = {
  free_pro: 20,
  max5x: 100,
  max20x: 200,
  team: 200,
  enterprise: 300,
  custom: 0,
};

const PLAN_LABELS: Record<UserSettings["subscription_plan"], string> = {
  free_pro: "Free / Pro ($20/mo)",
  max5x: "Max 5× ($100/mo)",
  max20x: "Max 20× ($200/mo)",
  team: "Team (~$200/seat/mo)",
  enterprise: "Enterprise (~$300/seat/mo)",
  custom: "Custom",
};

function fmtBytes(n: number): string {
  if (n >= 1e9) return `${(n / 1e9).toFixed(1)} GB`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)} MB`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(1)} KB`;
  return `${n} B`;
}

function fmtN(n: number): string {
  if (n >= 1e6) return `${(n / 1e6).toFixed(2)}M`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(1)}k`;
  return `${n}`;
}

function relativeTime(iso: string | null): string {
  if (!iso) return "never";
  const t = Date.parse(iso);
  if (Number.isNaN(t)) return "—";
  const diff = (Date.now() - t) / 1000;
  if (diff < 60) return `${diff.toFixed(0)}s ago`;
  if (diff < 3600) return `${(diff / 60).toFixed(0)}m ago`;
  if (diff < 86400) return `${(diff / 3600).toFixed(1)}h ago`;
  return `${(diff / 86400).toFixed(1)}d ago`;
}

function HookRow({ h }: { h: HookHealthRow }) {
  const isStale =
    h.installed && h.total_events === 0;
  return (
    <tr className="border-t border-border">
      <td className="py-1 font-mono text-[11px]">{h.event_type}</td>
      <td className="text-center">
        {h.installed ? (
          <span className="px-1.5 py-0.5 rounded text-[10px] bg-green-500/15 text-green-700 dark:text-green-300">
            installed
          </span>
        ) : (
          <span className="px-1.5 py-0.5 rounded text-[10px] bg-muted text-muted-foreground">
            not installed
          </span>
        )}
      </td>
      <td className="text-center">
        {h.is_async ? (
          <span className="px-1.5 py-0.5 rounded text-[10px] bg-blue-500/15 text-blue-700 dark:text-blue-300">
            async
          </span>
        ) : (
          <span className="text-[10px] text-muted-foreground">sync</span>
        )}
      </td>
      <td className="text-right tabular-nums">{fmtN(h.total_events)}</td>
      <td
        className={`text-right tabular-nums ${isStale ? "text-amber-700 dark:text-amber-300" : "text-muted-foreground"}`}
      >
        {isStale ? "never fired" : relativeTime(h.last_fired_ts)}
      </td>
    </tr>
  );
}

function ModeSelector() {
  const settings = useUserSettings();
  const qc = useQueryClient();
  const [local, setLocal] = useState<UserSettings | null>(null);
  useEffect(() => {
    if (settings.data && !local) setLocal(settings.data);
  }, [settings.data, local]);

  if (!local) return null;

  const save = (next: UserSettings) => {
    setLocal(next);
    api.setUserSettings(next).then(() => {
      qc.invalidateQueries({ queryKey: ["user_settings"] });
    });
  };

  const setPlan = (plan: UserSettings["subscription_plan"]) => {
    const next: UserSettings = {
      ...local,
      subscription_plan: plan,
      subscription_monthly_usd:
        plan === "custom" ? local.subscription_monthly_usd : PLAN_DEFAULTS[plan],
    };
    save(next);
  };

  return (
    <Card title="Billing mode">
      <p className="text-[11px] text-muted-foreground mb-3">
        How should Dashboard render dollar figures?{" "}
        <strong>API-key mode</strong> treats the numbers as real money you owe
        Anthropic per token.{" "}
        <strong>Subscription mode</strong> treats them as the API-list-price
        equivalent of tokens you used — i.e. the value you extracted from your
        flat monthly fee, not actual spend.
      </p>
      <div className="space-y-3 text-xs">
        <div>
          <div className="font-medium mb-1">Mode</div>
          <div className="flex gap-2">
            {(["auto", "api_key", "subscription"] as const).map((m) => (
              <button
                key={m}
                onClick={() => save({ ...local, user_mode: m })}
                className={`px-3 py-1 rounded border ${local.user_mode === m ? "bg-muted font-semibold" : ""}`}
              >
                {m === "auto"
                  ? `Auto (detected: ${settings.data?.effective_mode})`
                  : m === "api_key"
                    ? "API key"
                    : "Subscription"}
              </button>
            ))}
          </div>
          <div className="text-[10px] text-muted-foreground mt-1">
            Auto picks API-key mode when an Anthropic key is found in the macOS
            Keychain ({settings.data?.has_api_key_in_keychain ? "✓ found" : "not found"}
            ); falls back to Subscription otherwise.
          </div>
        </div>

        {(local.user_mode === "subscription" ||
          (local.user_mode === "auto" &&
            settings.data?.effective_mode === "subscription")) && (
          <>
            <div>
              <div className="font-medium mb-1">Subscription plan</div>
              <div className="flex flex-wrap gap-2">
                {(Object.keys(PLAN_LABELS) as UserSettings["subscription_plan"][]).map(
                  (p) => (
                    <button
                      key={p}
                      onClick={() => setPlan(p)}
                      className={`px-3 py-1 rounded border ${local.subscription_plan === p ? "bg-muted font-semibold" : ""}`}
                    >
                      {PLAN_LABELS[p]}
                    </button>
                  ),
                )}
              </div>
            </div>
            <div>
              <div className="font-medium mb-1">Monthly fee you pay (USD)</div>
              <input
                type="number"
                step="1"
                min="0"
                className="px-2 py-1 rounded border bg-background w-32"
                value={local.subscription_monthly_usd}
                onChange={(e) =>
                  setLocal({
                    ...local,
                    subscription_monthly_usd: parseFloat(e.target.value) || 0,
                    subscription_plan: "custom",
                  })
                }
                onBlur={() => save(local)}
              />
              <span className="text-[10px] text-muted-foreground ml-2">
                used to compute "ROI" and "value extracted from subscription" on
                Dashboard
              </span>
            </div>
          </>
        )}
      </div>
    </Card>
  );
}

type ActionId = "dry" | "rescan" | "purge" | "uninstall";

function ControlsCard() {
  const qc = useQueryClient();
  const [busy, setBusy] = useState<ActionId | null>(null);
  const [confirming, setConfirming] = useState<ActionId | null>(null);
  const [result, setResult] = useState<{
    ok: boolean;
    msg: string;
    id: number;
  } | null>(null);

  // Auto-clear a stale "click to confirm" state after 5 s.
  useEffect(() => {
    if (!confirming) return;
    const t = setTimeout(() => setConfirming(null), 5000);
    return () => clearTimeout(t);
  }, [confirming]);

  // Auto-fade the result banner after 6 s.
  useEffect(() => {
    if (!result) return;
    const id = result.id;
    const t = setTimeout(
      () => setResult((cur) => (cur && cur.id === id ? null : cur)),
      6000,
    );
    return () => clearTimeout(t);
  }, [result]);

  const tell = (ok: boolean, msg: string) =>
    setResult({ ok, msg, id: Date.now() });

  async function run(
    id: ActionId,
    op: () => Promise<{ ok: boolean; msg: string }>,
  ) {
    setBusy(id);
    setConfirming(null);
    try {
      const r = await op();
      tell(r.ok, r.msg);
    } catch (e) {
      tell(false, `${e}`);
    } finally {
      setBusy(null);
    }
  }

  const onDryRun = () =>
    run("dry", async () => {
      const r = await api.dryRunCheck();
      return r.ok
        ? {
            ok: true,
            msg: `Dry-run probe round-tripped (raw_event id ${r.roundtrip_event_id}). Hooks are wired correctly.`,
          }
        : { ok: false, msg: `Dry-run failed: ${r.error ?? "no detail"}` };
    });

  const onRescan = () =>
    run("rescan", async () => {
      await api.triggerBackfill();
      qc.invalidateQueries({ queryKey: ["observer_status"] });
      qc.invalidateQueries({ queryKey: ["summary"] });
      return { ok: true, msg: "Re-scan started. Stats will refresh as files are imported." };
    });

  const onPurge = () =>
    run("purge", async () => {
      const n = await api.purgeNoisyAudit();
      qc.invalidateQueries({ queryKey: ["audit", 50] });
      return {
        ok: true,
        msg:
          n === 0
            ? "Nothing to purge — already clean."
            : `Deleted ${n} legacy insert_raw_event audit rows.`,
      };
    });

  const onUninstallClick = () => {
    if (confirming !== "uninstall") {
      setConfirming("uninstall");
      return;
    }
    run("uninstall", async () => {
      const r = await api.hookUninstall();
      qc.invalidateQueries({ queryKey: ["observer_status"] });
      return {
        ok: true,
        msg: `Removed ${r.removed_hooks} Observer hook entries from settings.json. Other tools' hooks (if any) preserved.`,
      };
    });
  };

  const btn = (
    id: ActionId,
    label: string,
    onClick: () => void,
    danger = false,
  ) => {
    const isBusy = busy === id;
    const isConfirming = confirming === id;
    const classes = [
      "px-3 py-1.5 rounded border text-xs",
      danger ? "text-destructive border-destructive/40" : "",
      isConfirming ? "bg-destructive text-white border-destructive" : "",
      isBusy ? "opacity-60 cursor-wait" : "hover:bg-muted",
    ].join(" ");
    return (
      <button
        key={id}
        className={classes}
        disabled={isBusy || (busy !== null && busy !== id)}
        onClick={onClick}
      >
        {isBusy
          ? `${label}…`
          : isConfirming
            ? "Click again to confirm"
            : label}
      </button>
    );
  };

  return (
    <Card title="Controls">
      <div className="flex flex-wrap gap-2">
        {btn("dry", "Run dry-run probe", onDryRun)}
        {btn("rescan", "Re-scan ~/.claude/projects/", onRescan)}
        {btn("purge", "Purge legacy audit noise", onPurge)}
        {btn("uninstall", "Uninstall Observer hooks", onUninstallClick, true)}
      </div>
      {result && (
        <div
          className={`mt-3 px-3 py-2 rounded text-xs ${result.ok ? "bg-green-500/10 text-green-700 dark:text-green-300" : "bg-red-500/10 text-destructive"}`}
        >
          {result.ok ? "✓" : "✗"} {result.msg}
        </div>
      )}
      {confirming === "uninstall" && !busy && (
        <div className="mt-2 text-[10px] text-muted-foreground">
          This will remove Observer's hook entries from{" "}
          <code>~/.claude/settings.json</code>. Other tools' hooks (if any)
          are preserved byte-for-byte. Click the red button again within 5 s
          to confirm, or click anywhere else to cancel.
        </div>
      )}
    </Card>
  );
}

export default function Transparency() {
  const status = useObserverStatus();
  const audit = useTransparency(50);

  const s = status.data;

  return (
    <div className="p-8 space-y-4 max-w-[1100px] mx-auto">
      <div>
        <h1 className="text-2xl font-semibold">Transparency</h1>
        <p className="text-xs text-muted-foreground mt-1">
          Observer is a third-party tool that watches your Claude Code activity.
          This page shows you everything it has installed on your machine, every
          hook it's listening to, and every significant action it's taken — so
          you can verify it's behaving exactly as advertised.
        </p>
      </div>

      <ModeSelector />

      <Card title="What Observer manages on this machine">
        <div className="grid grid-cols-2 gap-4 text-xs">
          <div>
            <div className="text-muted-foreground">settings.json</div>
            <div className="font-mono break-all">{s?.settings_path}</div>
            <div className="mt-0.5">
              {s?.settings_managed ? (
                <span className="text-green-700 dark:text-green-300">
                  ✓ hooks installed
                </span>
              ) : (
                <span className="text-muted-foreground">
                  not installed — go to Welcome to set up
                </span>
              )}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">hook binary</div>
            <div className="font-mono break-all">{s?.hook_binary_path}</div>
            <div className="text-muted-foreground text-[10px] mt-0.5">
              spawned by Claude Code on every hook event; writes a row and exits
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">database</div>
            <div className="font-mono break-all">{s?.db_path}</div>
            <div className="text-muted-foreground mt-0.5">
              {fmtBytes(s?.db_bytes ?? 0)} ·{" "}
              {fmtN(s?.raw_events_total ?? 0)} raw events ·{" "}
              {fmtN(s?.sessions_total ?? 0)} sessions
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">network</div>
            <div>
              <span className="text-green-700 dark:text-green-300">
                ✓ no telemetry sent
              </span>
            </div>
            <div className="text-muted-foreground text-[10px] mt-0.5">
              everything stays on this machine. (Future versions may
              optionally check for pricing-table updates from a public
              endpoint; you'll get a toggle.)
            </div>
          </div>
        </div>
      </Card>

      <Card title="Hook activity">
        <p className="text-[11px] text-muted-foreground mb-2">
          The 16 hook events Observer subscribes to. <em>installed</em> = present
          in your settings.json; <em>async</em> = registered with{" "}
          <code>async: true</code> so the hook write doesn't stall Claude;{" "}
          <em>last fired</em> tells you whether the wiring is actually working —
          a row showing "never fired" while installed usually means Claude Code
          hasn't triggered that event yet, not a bug.
        </p>
        <table className="text-xs w-full">
          <thead className="text-muted-foreground">
            <tr>
              <th className="text-left">event</th>
              <th className="text-center">state</th>
              <th className="text-center">mode</th>
              <th className="text-right">events captured</th>
              <th className="text-right">last fired</th>
            </tr>
          </thead>
          <tbody>
            {(s?.hooks ?? []).map((h) => (
              <HookRow key={h.event_type} h={h} />
            ))}
          </tbody>
        </table>
      </Card>

      <Card title="Significant actions (last 50)">
        <p className="text-[11px] text-muted-foreground mb-2">
          Install / uninstall events, backfill summaries, and any hook failures.
          High-frequency per-event writes (~thousands per session) are{" "}
          <strong>not</strong> recorded here — those are visible via{" "}
          <em>events captured</em> above.
        </p>
        {(audit.data ?? []).length === 0 ? (
          <div className="text-xs text-muted-foreground py-4">
            No significant actions yet. The log fills with install/uninstall,
            backfill runs, and any error paths.
          </div>
        ) : (
          <div className="max-h-[300px] overflow-auto text-xs font-mono">
            {audit.data?.map((row, i) => (
              <div
                key={i}
                className={`py-0.5 ${row.ok ? "" : "text-destructive"}`}
              >
                <span className="text-muted-foreground">
                  {row.ts.replace("T", " ").slice(0, 19)}
                </span>{" "}
                {row.ok ? "✓" : "✗"} <strong>{row.actor}</strong>{" "}
                {row.action}
                {row.error_msg ? `  — ${row.error_msg}` : ""}
              </div>
            ))}
          </div>
        )}
      </Card>

      <ControlsCard />
    </div>
  );
}
