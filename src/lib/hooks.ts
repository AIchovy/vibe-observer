import { useEffect } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { api, onIngestNew } from "./tauri";

export function useLiveRefresh() {
  const qc = useQueryClient();
  useEffect(() => {
    const unlisten = onIngestNew(() => qc.invalidateQueries());
    return () => {
      void unlisten.then((u) => u());
    };
  }, [qc]);
}

export const useSummary = () =>
  useQuery({ queryKey: ["summary"], queryFn: api.getSummary });

export const useSessions = (limit = 20) =>
  useQuery({
    queryKey: ["sessions", limit],
    queryFn: () => api.listRecentSessions(limit),
  });

export const useTransparency = (limit = 100) =>
  useQuery({
    queryKey: ["audit", limit],
    queryFn: () => api.getTransparencyLog(limit),
  });

export const useObserverStatus = () =>
  useQuery({
    queryKey: ["observer_status"],
    queryFn: () => api.observerStatus(),
  });

export const useUserSettings = () =>
  useQuery({
    queryKey: ["user_settings"],
    queryFn: () => api.getUserSettings(),
  });

export const useCostByProject = (days = 30) =>
  useQuery({ queryKey: ["cost_by_project", days], queryFn: () => api.costByProject(days) });
export const useCostByModel = (days = 30) =>
  useQuery({ queryKey: ["cost_by_model", days], queryFn: () => api.costByModel(days) });
export const useCostByTool = (days = 30) =>
  useQuery({ queryKey: ["cost_by_tool", days], queryFn: () => api.costByTool(days) });
export const useDailyTrend = (days = 30) =>
  useQuery({ queryKey: ["daily_trend", days], queryFn: () => api.dailyCostTrend(days) });
export const useCacheStats = () =>
  useQuery({ queryKey: ["cache_stats"], queryFn: () => api.cacheStats() });
export const useTopSessions = (limit = 10, by: "cost" | "tools" | "tokens" = "cost") =>
  useQuery({ queryKey: ["top_sessions", limit, by], queryFn: () => api.topSessions(limit, by) });
export const useToolHeatmap = (days = 30) =>
  useQuery({ queryKey: ["tool_heatmap", days], queryFn: () => api.toolHeatmap(days) });
export const useTopToolsByCalls = (days = 30, limit = 10) =>
  useQuery({
    queryKey: ["top_tools_by_calls", days, limit],
    queryFn: () => api.topToolsByCalls(days, limit),
  });
export const useFileAccess = (days = 30, limit = 20) =>
  useQuery({ queryKey: ["file_access", days, limit], queryFn: () => api.fileAccess(days, limit) });
export const useLoopWarnings = (days = 30) =>
  useQuery({ queryKey: ["loop_warnings", days], queryFn: () => api.loopWarnings(days) });
export const useSessionDetail = (session_id: string | null) =>
  useQuery({
    queryKey: ["session_detail", session_id],
    queryFn: () => api.sessionDetail(session_id!),
    enabled: !!session_id,
  });

export const useSessionTimeline = (session_id: string | null) =>
  useQuery({
    queryKey: ["session_timeline", session_id],
    queryFn: () => api.sessionTimeline(session_id!),
    enabled: !!session_id,
  });

export const useSessionSpans = (session_id: string | null) =>
  useQuery({
    queryKey: ["session_spans", session_id],
    queryFn: () => api.sessionSpans(session_id!),
    enabled: !!session_id,
  });

export const useEfficiencySessions = (
  days = 30,
  minCost = 1.0,
  limit = 10,
) =>
  useQuery({
    queryKey: ["efficiency_sessions", days, minCost, limit],
    queryFn: () => api.efficiencySessions(days, minCost, limit),
  });

export const useFileSessionUses = (path: string | null, days = 30) =>
  useQuery({
    queryKey: ["file_session_uses", path, days],
    queryFn: () => api.fileSessionUses(path!, days),
    enabled: !!path,
  });
