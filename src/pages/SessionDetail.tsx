import { useMemo, useRef, useState } from "react";
import { Card } from "@/components/Card";
import { SessionGantt } from "@/components/SessionGantt";
import {
  useSessionDetail,
  useSessionSpans,
  useSessionTimeline,
} from "@/lib/hooks";
import { splitProject } from "@/lib/projectPath";
import type { TimelineItem } from "@/lib/tauri";

function fmtT(v: number) {
  if (v >= 1e6) return `${(v / 1e6).toFixed(2)}M`;
  if (v >= 1e3) return `${(v / 1e3).toFixed(1)}k`;
  return `${v}`;
}

function timeOnly(ts: string) {
  return ts.replace("T", " ").slice(11, 19);
}

/** A single chat-style row. Rendered roles: user / assistant / tool. */
function TimelineRow({ item }: { item: TimelineItem }) {
  if (item.kind === "session_start") {
    return (
      <div className="text-[10px] text-muted-foreground py-2 text-center border-y border-dashed border-border my-2">
        Session started in {item.text ?? "(unknown cwd)"} · {timeOnly(item.ts)}
      </div>
    );
  }
  if (item.kind === "compact") {
    return (
      <div className="text-[10px] text-muted-foreground py-2 text-center border-y border-dashed border-border my-2">
        ⤵ {item.text ?? "context compaction"} · {timeOnly(item.ts)}
      </div>
    );
  }

  if (item.kind === "user_prompt") {
    return (
      <ChatRow
        role="user"
        roleColor="bg-blue-500/15 text-blue-700 dark:text-blue-300"
        ts={item.ts}
      >
        <div className="whitespace-pre-wrap break-words text-sm">
          {item.text}
          {item.truncated && (
            <span className="text-muted-foreground">  …truncated</span>
          )}
        </div>
      </ChatRow>
    );
  }

  if (item.kind === "assistant_text") {
    return (
      <ChatRow
        role="assistant"
        roleColor="bg-violet-500/15 text-violet-700 dark:text-violet-300"
        ts={item.ts}
        modelBadge={item.model}
      >
        <div className="whitespace-pre-wrap break-words text-sm">
          {item.text}
          {item.truncated && (
            <span className="text-muted-foreground">  …truncated</span>
          )}
        </div>
      </ChatRow>
    );
  }

  if (item.kind === "tool_use") {
    const ok = item.success;
    const badge =
      ok === null
        ? null
        : ok === 1
          ? { label: "OK", cls: "bg-green-500/20 text-green-700 dark:text-green-300" }
          : { label: "FAIL", cls: "bg-red-500/20 text-red-700 dark:text-red-300" };
    return (
      <ChatRow
        role="tool"
        roleColor="bg-amber-500/15 text-amber-700 dark:text-amber-300"
        ts={item.ts}
      >
        <details className="text-xs">
          <summary className="cursor-pointer flex items-center gap-2">
            <span className="font-semibold">{item.tool_name ?? "tool"}</span>
            {item.duration_ms != null && (
              <span className="text-muted-foreground tabular-nums">
                {item.duration_ms}ms
              </span>
            )}
            {badge && (
              <span className={`px-1.5 rounded text-[10px] ${badge.cls}`}>
                {badge.label}
              </span>
            )}
            <span className="text-muted-foreground truncate">
              {item.tool_input
                ? prettySummary(item.tool_input)
                : "(no input)"}
            </span>
          </summary>
          {item.tool_input && (
            <pre className="mt-1 ml-1 bg-muted p-2 rounded text-[11px] whitespace-pre-wrap break-all max-h-64 overflow-auto">
              {item.tool_input}
              {item.truncated && (
                <span className="text-muted-foreground">  …truncated</span>
              )}
            </pre>
          )}
        </details>
      </ChatRow>
    );
  }

  if (item.kind === "tool_result") {
    // Subtle line — tool_use's badge already conveys success; this is
    // mostly here for visual rhythm.
    const errClass = item.is_error
      ? "text-red-700 dark:text-red-300"
      : "text-muted-foreground";
    return (
      <div className={`text-[10px] pl-12 py-0.5 ${errClass}`}>
        ↳ tool result · {item.is_error ? "error" : "ok"} · {timeOnly(item.ts)}
      </div>
    );
  }
  return null;
}

function ChatRow({
  role,
  roleColor,
  ts,
  modelBadge,
  children,
}: {
  role: string;
  roleColor: string;
  ts: string;
  modelBadge?: string | null;
  children: React.ReactNode;
}) {
  return (
    <div className="flex gap-3 py-2 border-b border-border last:border-b-0">
      <div className="w-20 shrink-0">
        <span
          className={`inline-block px-2 py-0.5 rounded text-[10px] font-semibold ${roleColor}`}
        >
          {role}
        </span>
      </div>
      <div className="flex-1 min-w-0">
        {children}
        <div className="text-[10px] text-muted-foreground mt-1 flex gap-2">
          <span>{timeOnly(ts)}</span>
          {modelBadge && <span>· {modelBadge}</span>}
        </div>
      </div>
    </div>
  );
}

/** Strip outer JSON braces and ellipsize for the collapsed tool_use one-liner. */
function prettySummary(input: string): string {
  const cleaned = input.replace(/^[{[]+|[}\]]+$/g, "").replace(/\s+/g, " ");
  return cleaned.length > 120 ? cleaned.slice(0, 120) + "…" : cleaned;
}

type FilterKind = "all" | "chat" | "tools" | "errors";

export default function SessionDetail({
  sessionId,
  onBack,
}: {
  sessionId: string;
  onBack: () => void;
}) {
  const detail = useSessionDetail(sessionId);
  const timeline = useSessionTimeline(sessionId);
  const spans = useSessionSpans(sessionId);
  const [filter, setFilter] = useState<FilterKind>("all");
  const chatScrollRef = useRef<HTMLDivElement>(null);
  const [highlightIdx, setHighlightIdx] = useState<number | null>(null);

  function jumpToTimelineIdx(idx: number | null) {
    if (idx == null) return;
    setHighlightIdx(idx);
    setFilter("all"); // make sure target row isn't filtered out
    // Defer DOM scroll until after render of `all` filter applies.
    requestAnimationFrame(() => {
      const el = chatScrollRef.current?.querySelector(
        `[data-timeline-idx="${idx}"]`,
      ) as HTMLElement | null;
      if (el && chatScrollRef.current) {
        const container = chatScrollRef.current;
        container.scrollTo({
          top: el.offsetTop - container.offsetTop - 40,
          behavior: "smooth",
        });
      }
      // Fade highlight after a moment.
      setTimeout(() => setHighlightIdx((cur) => (cur === idx ? null : cur)), 1800);
    });
  }

  const filtered = useMemo(() => {
    const items = timeline.data ?? [];
    if (filter === "all") return items;
    if (filter === "chat")
      return items.filter(
        (i) =>
          i.kind === "user_prompt" ||
          i.kind === "assistant_text" ||
          i.kind === "session_start" ||
          i.kind === "compact",
      );
    if (filter === "tools")
      return items.filter((i) => i.kind === "tool_use" || i.kind === "tool_result");
    return items.filter(
      (i) =>
        (i.kind === "tool_use" && i.success === 0) ||
        (i.kind === "tool_result" && i.is_error === true),
    );
  }, [timeline.data, filter]);

  const stats = useMemo(() => {
    const items = timeline.data ?? [];
    return {
      user_turns: items.filter((i) => i.kind === "user_prompt").length,
      assistant_turns: items.filter((i) => i.kind === "assistant_text").length,
      tools: items.filter((i) => i.kind === "tool_use").length,
      failures: items.filter((i) => i.kind === "tool_use" && i.success === 0).length,
      compacts: items.filter((i) => i.kind === "compact").length,
    };
  }, [timeline.data]);

  if (detail.isLoading || timeline.isLoading) {
    return <div className="p-8">Loading…</div>;
  }
  if (detail.error || !detail.data) {
    return (
      <div className="p-8 text-destructive">
        Failed to load session: {String(detail.error)}
      </div>
    );
  }
  const s = detail.data.session;

  return (
    <div className="p-6 space-y-3 max-w-[1100px] mx-auto">
      <div className="flex items-center gap-2">
        <button
          className="px-2 py-1 rounded border text-sm"
          onClick={onBack}
        >
          ← Back
        </button>
        <h1 className="text-xl font-semibold truncate">Session {s.session_id}</h1>
      </div>

      <Card title="Overview">
        <div className="grid grid-cols-4 gap-3 text-sm">
          <div>
            <div className="text-muted-foreground">Project</div>
            {(() => {
              const { root, worktree } = splitProject(s.project_path);
              return (
                <div className="truncate" title={s.project_path ?? ""}>
                  {root}
                  {worktree && (
                    <span className="text-muted-foreground">
                      {" · "}
                      {worktree}
                    </span>
                  )}
                </div>
              );
            })()}
          </div>
          <div>
            <div className="text-muted-foreground">Started</div>
            <div>{s.started_at.replace("T", " ").slice(0, 19)}</div>
          </div>
          <div>
            <div className="text-muted-foreground">Model</div>
            <div>{s.model ?? "-"}</div>
          </div>
          <div>
            <div className="text-muted-foreground">Cost</div>
            <div className="font-semibold">${s.cost_usd.toFixed(4)}</div>
          </div>
          <div>
            <div className="text-muted-foreground">Conversation</div>
            <div>
              {stats.user_turns} prompts · {stats.assistant_turns} responses
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">Tool calls</div>
            <div>
              {stats.tools}
              {stats.failures > 0 && (
                <span className="text-destructive ml-1">
                  ({stats.failures} failed)
                </span>
              )}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">Tokens</div>
            <div>
              in {fmtT(s.input_tokens)} · out {fmtT(s.output_tokens)} · cache {fmtT(s.cache_read_tokens)}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">Compactions</div>
            <div>{stats.compacts}</div>
          </div>
        </div>
      </Card>

      <Card title="Trace (click a bar to jump to that step below)">
        <SessionGantt
          spans={spans.data ?? []}
          onItemClick={jumpToTimelineIdx}
        />
      </Card>

      <Card
        title={`Conversation (${filtered.length} / ${timeline.data?.length ?? 0} items)`}
      >
        <div className="flex gap-1 mb-3 text-xs">
          {(["all", "chat", "tools", "errors"] as const).map((f) => (
            <button
              key={f}
              onClick={() => setFilter(f)}
              className={`px-2 py-1 rounded ${filter === f ? "bg-muted" : "text-muted-foreground"}`}
            >
              {f}
            </button>
          ))}
        </div>
        <div ref={chatScrollRef} className="max-h-[700px] overflow-y-auto">
          {filtered.length === 0 ? (
            <div className="text-sm text-muted-foreground py-6 text-center">
              No items for filter "{filter}".
            </div>
          ) : (
            filtered.map((item) => (
              <div
                key={item.idx}
                data-timeline-idx={item.idx}
                className={
                  highlightIdx === item.idx
                    ? "transition-colors bg-yellow-500/15 rounded"
                    : "transition-colors"
                }
              >
                <TimelineRow item={item} />
              </div>
            ))
          )}
        </div>
      </Card>
    </div>
  );
}
