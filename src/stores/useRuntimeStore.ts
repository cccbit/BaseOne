import { create } from "zustand";
import { api } from "@/services/api";
import type {
  RuntimeLogLine,
  RuntimeSession,
  SessionMetrics,
  StartProjectRequest,
} from "@/types";

const MAX_LOG_LINES = 2000;

interface RuntimeStoreState {
  sessions: RuntimeSession[];
  activeSessionId: string | null;
  logsBySession: Record<string, RuntimeLogLine[]>;
  metricsBySession: Record<string, SessionMetrics>;
  loading: boolean;
  startingProjectIds: Record<string, boolean>;
  stoppingSessionIds: Record<string, boolean>;

  fetchSessions: () => Promise<void>;
  fetchMetrics: () => Promise<void>;
  selectSession: (sessionId: string) => Promise<void>;
  startProject: (req: StartProjectRequest) => Promise<RuntimeSession>;
  stopSession: (sessionId: string) => Promise<void>;
  restartSession: (sessionId: string) => Promise<RuntimeSession>;
  clearLogs: (sessionId: string) => Promise<void>;
  clearHistory: () => Promise<number>;
  deleteSession: (sessionId: string) => Promise<void>;
  appendLogEvent: (sessionId: string, entry: RuntimeLogLine) => void;
  upsertSessionFromEvent: (session: RuntimeSession) => void;
}

export const useRuntimeStore = create<RuntimeStoreState>((set, get) => ({
  sessions: [],
  activeSessionId: null,
  logsBySession: {},
  metricsBySession: {},
  loading: false,
  startingProjectIds: {},
  stoppingSessionIds: {},

  fetchSessions: async () => {
    set({ loading: true });
    try {
      const sessions = await api.listRuntimeSessions(60);
      set((state) => {
        const preferred =
          state.activeSessionId && sessions.some((s) => s.id === state.activeSessionId)
            ? state.activeSessionId
            : sessions.find((s) => s.status === "running")?.id ?? sessions[0]?.id ?? null;
        return { sessions, activeSessionId: preferred, loading: false };
      });
      const current = get().activeSessionId;
      if (current && !get().logsBySession[current]) {
        const logs = await api.getRuntimeLogs(current, 1000);
        set((s) => ({
          logsBySession: { ...s.logsBySession, [current]: logs },
        }));
      }
    } catch {
      set({ loading: false });
    }
  },

  fetchMetrics: async () => {
    const hasRunning = get().sessions.some(
      (s) => s.status === "running" || s.status === "starting"
    );
    if (!hasRunning) {
      if (Object.keys(get().metricsBySession).length > 0) {
        set({ metricsBySession: {} });
      }
      return;
    }
    try {
      const list = await api.getRuntimeMetrics();
      const map: Record<string, SessionMetrics> = {};
      for (const item of list) {
        map[item.sessionId] = item;
      }
      set({ metricsBySession: map });
    } catch {
      // ignore transient sampling error
    }
  },

  selectSession: async (sessionId) => {
    set({ activeSessionId: sessionId });
    try {
      const logs = await api.getRuntimeLogs(sessionId, 1000);
      set((s) => ({
        logsBySession: { ...s.logsBySession, [sessionId]: logs },
      }));
    } catch {
      // ignore
    }
  },

  startProject: async (req) => {
    set((s) => ({
      startingProjectIds: { ...s.startingProjectIds, [req.projectId]: true },
    }));
    try {
      const session = await api.startProjectSession(req);
      set((s) => ({
        sessions: [session, ...s.sessions.filter((x) => x.id !== session.id)],
        activeSessionId: session.id,
        startingProjectIds: { ...s.startingProjectIds, [req.projectId]: false },
      }));
      const logs = await api.getRuntimeLogs(session.id, 500);
      set((s) => ({
        logsBySession: { ...s.logsBySession, [session.id]: logs },
      }));
      // 立即采样一次以建立 CPU 基线并显示初始内存
      get().fetchMetrics();
      return session;
    } catch (err) {
      set((s) => ({
        startingProjectIds: { ...s.startingProjectIds, [req.projectId]: false },
      }));
      throw err;
    }
  },

  stopSession: async (sessionId) => {
    set((s) => ({
      stoppingSessionIds: { ...s.stoppingSessionIds, [sessionId]: true },
    }));
    try {
      const updated = await api.stopProjectSession(sessionId);
      set((s) => {
        const nextMetrics = { ...s.metricsBySession };
        delete nextMetrics[sessionId];
        return {
          sessions: s.sessions.map((item) => (item.id === sessionId ? updated : item)),
          metricsBySession: nextMetrics,
          stoppingSessionIds: { ...s.stoppingSessionIds, [sessionId]: false },
        };
      });
    } catch (err) {
      set((s) => ({
        stoppingSessionIds: { ...s.stoppingSessionIds, [sessionId]: false },
      }));
      throw err;
    }
  },

  restartSession: async (sessionId) => {
    const newSession = await api.restartProjectSession(sessionId);
    await get().fetchSessions();
    set({ activeSessionId: newSession.id });
    get().fetchMetrics();
    return newSession;
  },

  clearLogs: async (sessionId) => {
    await api.clearRuntimeLogs(sessionId);
    set((s) => ({
      logsBySession: { ...s.logsBySession, [sessionId]: [] },
    }));
  },

  clearHistory: async () => {
    const removedCount = await api.clearRuntimeHistory();
    set((state) => {
      const remaining = state.sessions.filter(
        (s) => s.status === "running" || s.status === "starting" || s.status === "stopping"
      );
      const nextLogs: Record<string, RuntimeLogLine[]> = {};
      for (const s of remaining) {
        if (state.logsBySession[s.id]) {
          nextLogs[s.id] = state.logsBySession[s.id];
        }
      }
      const nextActive =
        state.activeSessionId && remaining.some((s) => s.id === state.activeSessionId)
          ? state.activeSessionId
          : remaining[0]?.id ?? null;
      return {
        sessions: remaining,
        logsBySession: nextLogs,
        activeSessionId: nextActive,
      };
    });
    return removedCount;
  },

  deleteSession: async (sessionId) => {
    await api.deleteRuntimeSession(sessionId);
    set((state) => {
      const remaining = state.sessions.filter((s) => s.id !== sessionId);
      const nextLogs = { ...state.logsBySession };
      delete nextLogs[sessionId];
      const nextActive =
        state.activeSessionId === sessionId
          ? remaining[0]?.id ?? null
          : state.activeSessionId;
      return {
        sessions: remaining,
        logsBySession: nextLogs,
        activeSessionId: nextActive,
      };
    });
  },

  appendLogEvent: (sessionId, entry) => {
    set((state) => {
      const existing = state.logsBySession[sessionId] ?? [];
      if (existing.length > 0 && existing[existing.length - 1].seq === entry.seq) {
        return state;
      }
      const next =
        existing.length >= MAX_LOG_LINES
          ? [...existing.slice(existing.length - MAX_LOG_LINES + 1), entry]
          : [...existing, entry];
      return {
        logsBySession: {
          ...state.logsBySession,
          [sessionId]: next,
        },
      };
    });
  },

  upsertSessionFromEvent: (session) => {
    set((state) => {
      const exists = state.sessions.some((s) => s.id === session.id);
      const sessions = exists
        ? state.sessions.map((s) => (s.id === session.id ? session : s))
        : [session, ...state.sessions];
      const nextMetrics = { ...state.metricsBySession };
      if (session.status !== "running" && session.status !== "starting") {
        delete nextMetrics[session.id];
      }
      return { sessions, metricsBySession: nextMetrics };
    });
  },
}));
